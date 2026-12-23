//! Resumable downloads into a `.partial` file: one ranged request per piece,
//! so a stalled connection fails within a bounded time instead of hanging,
//! and every piece resumes where the file ends. HTTPS only.
//!
//! Pieces share one kept-alive connection per host, and grow while they
//! arrive quickly: a new connection per piece restarted TCP's slow start
//! every 8 MiB and held a fast link to about a third of its speed.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use color_eyre::eyre::{Result, bail, eyre};

/// Bytes asked for by the first request, and by the next after a failure.
const FIRST_PIECE: u64 = 8 << 20;
/// The most asked for in one request.
const MAX_PIECE: u64 = 64 << 20;
/// How long one piece may take: a first piece slower than about 27 KB/s fails.
const PIECE_TIME: Duration = Duration::from_secs(300);
/// A piece that arrives this quickly doubles the next one, which at the same
/// speed then takes under half of `PIECE_TIME`.
const GROW_UNDER: Duration = Duration::from_secs(60);
const ATTEMPTS: u32 = 3;
/// Minimum total file size to attempt parallel `If-Range` chunk downloads.
const PARALLEL_THRESHOLD: u64 = 128 << 20;
/// Number of parallel chunk workers for large files.
const PARALLEL_WORKERS: usize = 4;

static UNIQUE_COUNTER: AtomicU64 = AtomicU64::new(0);

/// One file to fetch.
pub struct Download<'a> {
    pub url: &'a str,
    pub user_agent: &'a str,
    /// The file's size, when known in advance; the download stops there.
    pub size: Option<u64>,
    pub canceled: Option<&'a AtomicBool>,
}

fn unique_suffix() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let seq = UNIQUE_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}-{nanos}-{seq}", std::process::id())
}

fn sibling_path(path: &Path, label: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .map(std::ffi::OsStr::to_os_string)
        .unwrap_or_else(|| "file".into());
    name.push(format!(".{label}-{}", unique_suffix()));
    path.with_file_name(name)
}

/// Atomically publishes `staged` at `destination`, moving any existing
/// `destination` aside to a unique sibling `.backup` first and restoring it
/// if the rename fails. Removes the backup only after success.
pub fn publish_with_backup(staged: &Path, destination: &Path) -> std::io::Result<()> {
    // Verify `staged` exists before moving an existing `destination` aside.
    std::fs::symlink_metadata(staged)?;
    if std::fs::symlink_metadata(destination).is_err() {
        return std::fs::rename(staged, destination);
    }
    let backup = sibling_path(destination, "backup");
    std::fs::rename(destination, &backup)?;
    match std::fs::rename(staged, destination) {
        Ok(()) => {
            let _ = std::fs::remove_file(&backup);
            Ok(())
        }
        Err(error) => {
            let _ = std::fs::remove_file(destination);
            if let Err(restore_err) = std::fs::rename(&backup, destination) {
                tracing::warn!(
                    %restore_err,
                    backup = %backup.display(),
                    destination = %destination.display(),
                    "failed to restore backup after publish failure"
                );
            }
            Err(error)
        }
    }
}

/// Fetches `download` into `partial`, appending to what it already holds.
/// `progress` hears the file's length as it grows. A failure says why in a
/// person's words (`net::unreachable`).
pub fn download(
    download: &Download<'_>,
    partial: &Path,
    mut progress: impl FnMut(u64),
) -> Result<()> {
    let canceled = || {
        download
            .canceled
            .is_some_and(|flag| flag.load(Ordering::Relaxed))
    };
    let mut have = std::fs::metadata(partial).map_or(0, |metadata| metadata.len());
    progress(have);
    if download.size.is_some_and(|size| have >= size) {
        return Ok(());
    }
    if canceled() {
        bail!("download canceled");
    }
    // For large files with a known size, try prefix-preserving parallel
    // `If-Range` chunks first when the server provides a strong quoted ETag.
    // Any non-cancel failure falls through to single-stream resume.
    if let Some(total_size) = download.size
        && total_size >= PARALLEL_THRESHOLD
    {
        match try_parallel_download(
            download,
            partial,
            have,
            total_size,
            PARALLEL_WORKERS,
            &canceled,
            &mut progress,
            |url| {
                super::agent(url, |config| {
                    config
                        .https_only(true)
                        .max_redirects(10)
                        .timeout_recv_response(Some(Duration::from_secs(60)))
                        .timeout_recv_body(Some(PIECE_TIME))
                })
            },
        ) {
            Ok(true) => return Ok(()),
            Ok(false) => {
                have = std::fs::metadata(partial).map_or(0, |metadata| metadata.len());
            }
            Err(error) if canceled() => return Err(error),
            Err(error) => {
                tracing::warn!(
                    %error,
                    host = %super::host(download.url),
                    "parallel download failed; falling back to single-stream"
                );
                have = std::fs::metadata(partial).map_or(0, |metadata| metadata.len());
            }
        }
    }
    // Keep one open file handle across all ranged pieces: reopening and closing
    // `.partial` on every piece triggers Windows Defender's on-close scan
    // (IRP_MJ_CLEANUP) dozens to hundreds of times per model download.
    let mut file: Option<File> = None;
    // Hugging Face redirects every request to a signed CDN URL; later pieces
    // go there directly, and back through the original when it expires.
    let mut location = download.url.to_owned();
    let mut connection = None;
    let mut size = FIRST_PIECE;
    let mut failures = 0;
    loop {
        progress(have);
        if download.size.is_some_and(|size| have >= size) {
            if let Some(open) = file.as_ref() {
                open.sync_all()?;
            }
            return Ok(());
        }
        if canceled() {
            bail!("download canceled");
        }
        let started = Instant::now();
        match piece(
            download,
            &location,
            size,
            &mut connection,
            partial,
            &mut file,
            &mut have,
            &canceled,
            &mut progress,
        ) {
            Ok(Piece::More(final_url)) => {
                location = final_url;
                failures = 0;
                if started.elapsed() < GROW_UNDER {
                    size = (size * 2).min(MAX_PIECE);
                }
            }
            Ok(Piece::Done) => {
                if let Some(open) = file.as_ref() {
                    open.sync_all()?;
                }
                return Ok(());
            }
            Err(error) if canceled() => return Err(error),
            Err(error) => {
                failures += 1;
                tracing::warn!(%error, failures, host = %super::host(download.url), "download piece failed");
                if failures >= ATTEMPTS {
                    return Err(error);
                }
                // A signed CDN link may have expired: ask the original again,
                // on a new connection, for a first-sized piece.
                location = download.url.to_owned();
                connection = None;
                size = FIRST_PIECE;
                std::thread::sleep(Duration::from_secs(2));
            }
        }
    }
}

enum Piece {
    /// More to fetch, from this URL.
    More(String),
    /// The server sent the whole rest of the file.
    Done,
}

/// A kept-alive agent and the host it was made for, so each host keeps its
/// own proxy (`super::agent`).
type Connection = Option<(String, ureq::Agent)>;

#[allow(clippy::too_many_arguments)]
fn piece(
    download: &Download<'_>,
    url: &str,
    size: u64,
    connection: &mut Connection,
    partial: &Path,
    file_slot: &mut Option<File>,
    have: &mut u64,
    canceled: &impl Fn() -> bool,
    progress: &mut impl FnMut(u64),
) -> Result<Piece> {
    let start_offset = *have;
    let end = download
        .size
        .map_or(start_offset + size, |whole| whole.min(start_offset + size))
        .saturating_sub(1);
    let host = super::host(url);
    if connection
        .as_ref()
        .is_some_and(|(made_for, _)| *made_for != host)
    {
        *connection = None;
    }
    let (_, agent) = connection.get_or_insert_with(|| {
        let agent = super::agent(url, |config| {
            config
                .https_only(true)
                .max_redirects(10)
                .timeout_recv_response(Some(Duration::from_secs(60)))
                .timeout_recv_body(Some(PIECE_TIME))
        });
        (host, agent)
    });
    let response = agent
        .get(url)
        .header("User-Agent", download.user_agent)
        .header("Range", format!("bytes={start_offset}-{end}"))
        .call();
    let mut response = match response {
        Ok(response) => response,
        // A range past the end: the file is already whole.
        Err(ureq::Error::StatusCode(416)) if start_offset > 0 && download.size.is_none() => {
            return Ok(Piece::Done);
        }
        Err(error) => return Err(eyre!(super::unreachable(download.url, &error))),
    };
    let final_url = ureq::ResponseExt::get_uri(&response).to_string();
    let status = response.status().as_u16();
    let whole = match status {
        206 => {
            let start = response
                .headers()
                .get("content-range")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.strip_prefix("bytes "))
                .and_then(|value| value.split_once('-'))
                .and_then(|(start, _)| start.parse::<u64>().ok());
            if start != Some(start_offset) {
                bail!("the server sent a different part of the file than asked for");
            }
            false
        }
        // No ranges: the whole file, from the start.
        200 => true,
        status => bail!(
            "{}",
            super::unreachable(download.url, &ureq::Error::StatusCode(status))
        ),
    };
    let file = match file_slot {
        Some(open) => open,
        None => file_slot.insert(
            OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .open(partial)?,
        ),
    };
    if whole {
        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
        *have = 0;
    } else {
        file.seek(SeekFrom::Start(*have))?;
    }
    let mut reader = response.body_mut().with_config().limit(u64::MAX).reader();
    let mut buffer = vec![0; 64 * 1024];
    let mut written = *have;
    loop {
        if canceled() {
            bail!("download canceled");
        }
        let read = reader.read(&mut buffer).map_err(|error| {
            eyre!(
                "{}",
                super::unreachable(download.url, &ureq::Error::Io(error))
            )
        })?;
        if read == 0 {
            break;
        }
        if download
            .size
            .is_some_and(|size| written + read as u64 > size)
        {
            bail!("the server sent more than the file's size");
        }
        file.write_all(&buffer[..read])?;
        written += read as u64;
        *have = written;
        progress(written);
    }
    file.flush()?;
    if whole || download.size.is_some_and(|size| written >= size) {
        return Ok(Piece::Done);
    }
    // A short piece ends the file when its size isn't known.
    if download.size.is_none() && written < end + 1 {
        return Ok(Piece::Done);
    }
    Ok(Piece::More(final_url))
}

/// Returns a trimmed strong quoted HTTP `ETag`, rejecting missing or weak
/// (`W/` / `w/`) validators.
fn strong_etag(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.len() < 2
        || trimmed.starts_with("W/")
        || trimmed.starts_with("w/")
        || !trimmed.starts_with('"')
        || !trimmed.ends_with('"')
        || trimmed.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return None;
    }
    Some(trimmed.to_owned())
}

/// Parses an HTTP `Content-Range: bytes <start>-<end>/<total|*>` header.
fn parse_content_range(header: &str) -> Option<(u64, u64, Option<u64>)> {
    let rest = header.trim().strip_prefix("bytes ")?;
    let (range_part, total_part) = rest.split_once('/')?;
    let (start_str, end_str) = range_part.split_once('-')?;
    if !start_str.bytes().all(|b| b.is_ascii_digit())
        || !end_str.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let start = start_str.parse::<u64>().ok()?;
    let end = end_str.parse::<u64>().ok()?;
    if start > end {
        return None;
    }
    let total = if total_part == "*" {
        None
    } else {
        if !total_part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let parsed = total_part.parse::<u64>().ok()?;
        if end >= parsed {
            return None;
        }
        Some(parsed)
    };
    Some((start, end, total))
}

/// Plans contiguous inclusive `(start, end)` chunks covering `[have, total)`.
fn plan_chunks(have: u64, total: u64, workers: usize) -> Vec<(u64, u64)> {
    if have >= total || workers == 0 {
        return Vec::new();
    }
    let remaining = total - have;
    let count = (workers as u64).min(remaining);
    let base = remaining / count;
    let extra = remaining % count;
    let mut chunks = Vec::with_capacity(count as usize);
    let mut cursor = have;
    for i in 0..count {
        let len = base + u64::from(i < extra);
        let end = cursor + len - 1;
        chunks.push((cursor, end));
        cursor = end + 1;
    }
    chunks
}

struct StagingDir {
    path: PathBuf,
}

impl StagingDir {
    fn create_sibling(partial: &Path) -> std::io::Result<Self> {
        let path = sibling_path(partial, "parts");
        std::fs::create_dir(&path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700));
        }
        Ok(Self { path })
    }

    fn part_path(&self, index: usize) -> PathBuf {
        self.path.join(format!("part-{index}"))
    }
}

impl Drop for StagingDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn create_part_file(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// Probes `download.url` with `GET Range: bytes=0-0` and `Accept-Encoding: identity`.
/// Returns `(final_url, strong_etag)` only when the server answers `206` with an
/// exact `Content-Range: bytes 0-0/<total_size>` and a strong quoted `ETag`.
fn probe_strong_etag(
    download: &Download<'_>,
    total_size: u64,
    make_agent: &(impl Fn(&str) -> ureq::Agent + Sync),
) -> Option<(String, String)> {
    let agent = make_agent(download.url);
    let mut response = agent
        .get(download.url)
        .header("User-Agent", download.user_agent)
        .header("Accept-Encoding", "identity")
        .header("Range", "bytes=0-0")
        .call()
        .ok()?;
    if response.status().as_u16() != 206 {
        return None;
    }
    let content_range = response
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())?;
    let (start, end, total) = parse_content_range(content_range)?;
    if start != 0 || end != 0 || total != Some(total_size) {
        return None;
    }
    let etag = response
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .and_then(strong_etag)?;
    let final_url = ureq::ResponseExt::get_uri(&response).to_string();
    // Drain the 1-byte probe body so the connection closes cleanly.
    let mut sink = [0u8; 8];
    let _ = response.body_mut().as_reader().read(&mut sink);
    Some((final_url, etag))
}

#[allow(clippy::too_many_arguments)]
fn fetch_chunk(
    url: &str,
    user_agent: &str,
    etag: &str,
    start: u64,
    end: u64,
    total_size: u64,
    part_path: &Path,
    canceled: &(impl Fn() -> bool + Sync),
    abort: &AtomicBool,
    parallel_bytes: &AtomicU64,
    make_agent: &(impl Fn(&str) -> ureq::Agent + Sync),
) -> Result<()> {
    if canceled() {
        abort.store(true, Ordering::Relaxed);
        bail!("download canceled");
    }
    let expected_len = end - start + 1;
    let agent = make_agent(url);
    let mut response = agent
        .get(url)
        .header("User-Agent", user_agent)
        .header("Accept-Encoding", "identity")
        .header("If-Range", etag)
        .header("Range", format!("bytes={start}-{end}"))
        .call()
        .map_err(|error| eyre!(super::unreachable(url, &error)))?;
    if response.status().as_u16() != 206 {
        bail!(
            "parallel chunk expected HTTP 206, got {}",
            response.status().as_u16()
        );
    }
    let content_range = response
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| eyre!("parallel chunk missing Content-Range"))?;
    let (resp_start, resp_end, resp_total) = parse_content_range(content_range)
        .ok_or_else(|| eyre!("parallel chunk returned invalid Content-Range"))?;
    if resp_start != start || resp_end != end || resp_total.is_some_and(|t| t != total_size) {
        bail!(
            "parallel chunk Content-Range mismatch: expected {start}-{end}/{total_size}, got {content_range}"
        );
    }
    let mut file = create_part_file(part_path)?;
    let mut reader = response.body_mut().with_config().limit(u64::MAX).reader();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut written = 0u64;
    loop {
        if canceled() {
            abort.store(true, Ordering::Relaxed);
            bail!("download canceled");
        }
        if abort.load(Ordering::Relaxed) {
            bail!("sibling parallel chunk failed");
        }
        let read = reader
            .read(&mut buffer)
            .map_err(|error| eyre!(super::unreachable(url, &ureq::Error::Io(error))))?;
        if read == 0 {
            break;
        }
        written += read as u64;
        if written > expected_len {
            bail!("parallel chunk exceeded requested range length");
        }
        file.write_all(&buffer[..read])?;
        parallel_bytes.fetch_add(read as u64, Ordering::Relaxed);
    }
    if written != expected_len {
        bail!("parallel chunk truncated: got {written} of {expected_len} bytes");
    }
    file.flush()?;
    Ok(())
}

/// Attempts a prefix-preserving parallel `If-Range` download into sibling
/// part files and appends them to `partial` at offset `have`.
///
/// Returns `Ok(true)` if the entire remaining file was fetched and appended,
/// `Ok(false)` if parallel mode was skipped (e.g. missing/weak ETag or
/// non-206 probe), or `Err` on failure (caller falls back unless canceled).
#[allow(clippy::too_many_arguments)]
fn try_parallel_download(
    download: &Download<'_>,
    partial: &Path,
    have: u64,
    total_size: u64,
    workers: usize,
    canceled: &(impl Fn() -> bool + Sync),
    progress: &mut impl FnMut(u64),
    make_agent: impl Fn(&str) -> ureq::Agent + Sync,
) -> Result<bool> {
    let chunks = plan_chunks(have, total_size, workers);
    if chunks.len() < 2 {
        return Ok(false);
    }
    let Some((final_url, etag)) = probe_strong_etag(download, total_size, &make_agent) else {
        return Ok(false);
    };
    if canceled() {
        bail!("download canceled");
    }
    let staging = StagingDir::create_sibling(partial)?;
    let abort = AtomicBool::new(false);
    let parallel_bytes = AtomicU64::new(have);
    let results: Vec<Result<()>> = std::thread::scope(|scope| {
        let handles: Vec<_> = chunks
            .iter()
            .enumerate()
            .map(|(index, &(start, end))| {
                let part_path = staging.part_path(index);
                let final_url = &final_url;
                let etag = &etag;
                let abort = &abort;
                let parallel_bytes = &parallel_bytes;
                let make_agent = &make_agent;
                scope.spawn(move || {
                    let result = fetch_chunk(
                        final_url,
                        download.user_agent,
                        etag,
                        start,
                        end,
                        total_size,
                        &part_path,
                        canceled,
                        abort,
                        parallel_bytes,
                        make_agent,
                    );
                    if result.is_err() {
                        abort.store(true, Ordering::Relaxed);
                    }
                    result
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| match handle.join() {
                Ok(res) => res,
                Err(_) => Err(eyre!("parallel download worker panicked")),
            })
            .collect()
    });
    if canceled() {
        bail!("download canceled");
    }
    for result in results {
        result?;
    }
    progress(parallel_bytes.load(Ordering::Relaxed).min(total_size));
    // Assemble part files in order while preserving the existing [0, have) prefix.
    let mut dest = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(partial)?;
    dest.seek(SeekFrom::Start(have))?;
    let mut buffer = vec![0u8; 64 * 1024];
    for index in 0..chunks.len() {
        if let Err(error) = (|| -> std::io::Result<()> {
            let mut part = File::open(staging.part_path(index))?;
            loop {
                let read = part.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                dest.write_all(&buffer[..read])?;
            }
            Ok(())
        })() {
            // Preserve the verified prefix on assembly failure before fallback.
            let _ = dest.set_len(have);
            return Err(error.into());
        }
    }
    dest.flush()?;
    dest.sync_all()?;
    progress(total_size);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("soor-net-download-{name}-{}", unique_suffix()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn publish_with_backup_replaces_existing_and_removes_backup() {
        let dir = temp_dir("publish-ok");
        let staged = dir.join("model.partial");
        let dest = dir.join("model.gguf");
        std::fs::write(&dest, b"old-model").unwrap();
        std::fs::write(&staged, b"new-model").unwrap();

        publish_with_backup(&staged, &dest).unwrap();

        assert_eq!(std::fs::read(&dest).unwrap(), b"new-model");
        assert!(!staged.exists());
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".backup-"))
            .collect();
        assert!(leftovers.is_empty(), "backup file should be removed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn publish_with_backup_creates_destination_when_missing() {
        let dir = temp_dir("publish-new");
        let staged = dir.join("model.partial");
        let dest = dir.join("model.gguf");
        std::fs::write(&staged, b"fresh-model").unwrap();

        publish_with_backup(&staged, &dest).unwrap();

        assert_eq!(std::fs::read(&dest).unwrap(), b"fresh-model");
        assert!(!staged.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn publish_with_backup_rolls_back_on_failed_replace() {
        let dir = temp_dir("publish-rollback");
        let staged = dir.join("missing.partial");
        let dest = dir.join("model.gguf");
        std::fs::write(&dest, b"existing-good").unwrap();

        let err = publish_with_backup(&staged, &dest);
        assert!(err.is_err());
        assert_eq!(std::fs::read(&dest).unwrap(), b"existing-good");
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".backup-"))
            .collect();
        assert!(leftovers.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn strong_etag_accepts_quoted_and_rejects_weak_or_unquoted() {
        assert_eq!(strong_etag(r#""abc123""#).as_deref(), Some(r#""abc123""#));
        assert_eq!(strong_etag(r#"  "abc"  "#).as_deref(), Some(r#""abc""#));
        assert_eq!(strong_etag(r#"W/"abc123""#), None);
        assert_eq!(strong_etag(r#"w/"abc123""#), None);
        assert_eq!(strong_etag("abc123"), None);
        assert_eq!(strong_etag(r#"""#), None);
        assert_eq!(strong_etag(""), None);
    }

    #[test]
    fn parse_content_range_validates_bounds() {
        assert_eq!(
            parse_content_range("bytes 0-0/100"),
            Some((0, 0, Some(100)))
        );
        assert_eq!(parse_content_range("bytes 10-19/*"), Some((10, 19, None)));
        assert_eq!(parse_content_range("bytes 20-10/100"), None);
        assert_eq!(parse_content_range("bytes 0-100/100"), None);
        assert_eq!(parse_content_range("items 0-5/10"), None);
    }

    #[test]
    fn plan_chunks_covers_remaining_bytes_without_overlap() {
        assert_eq!(
            plan_chunks(10, 20, 4),
            vec![(10, 12), (13, 15), (16, 17), (18, 19)]
        );
        assert_eq!(plan_chunks(10, 12, 4), vec![(10, 10), (11, 11)]);
        assert!(plan_chunks(20, 20, 4).is_empty());
        assert!(plan_chunks(0, 10, 0).is_empty());
    }

    fn spawn_mock_range_server(
        payload: Vec<u8>,
        etag: Option<String>,
        ignore_if_range_once: bool,
    ) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let total = payload.len();
            let mut saw_chunk = false;
            // Accept up to 8 requests (probe + up to 4 workers + slack).
            for stream in listener.incoming().take(8) {
                let Ok(mut stream) = stream else {
                    break;
                };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut range_hdr = None;
                let mut if_range_hdr = None;
                let mut line = String::new();
                loop {
                    line.clear();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    let lower = line.to_ascii_lowercase();
                    if let Some(val) = lower.strip_prefix("range:") {
                        range_hdr = Some(val.trim().to_owned());
                    } else if let Some(val) = lower.strip_prefix("if-range:") {
                        if_range_hdr = Some(val.trim().to_owned());
                    }
                }
                let (start, end) = range_hdr
                    .as_deref()
                    .and_then(|v| v.strip_prefix("bytes="))
                    .and_then(|v| v.split_once('-'))
                    .and_then(|(s, e)| Some((s.parse::<usize>().ok()?, e.parse::<usize>().ok()?)))
                    .unwrap_or((0, total - 1));
                let is_probe = start == 0 && end == 0;
                if ignore_if_range_once && !is_probe && !saw_chunk && if_range_hdr.is_some() {
                    saw_chunk = true;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nConnection: close\r\n\r\n"
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.write_all(&payload);
                    continue;
                }
                let end = end.min(total - 1);
                let slice = &payload[start..=end];
                let etag_line = etag
                    .as_deref()
                    .map(|e| format!("ETag: {e}\r\n"))
                    .unwrap_or_default();
                let resp = format!(
                    "HTTP/1.1 206 Partial Content\r\n{etag_line}Content-Range: bytes {start}-{end}/{total}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    slice.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.write_all(slice);
            }
        });
        (format!("http://{addr}/model.bin"), handle)
    }

    #[test]
    fn parallel_download_preserves_prefix_with_strong_etag() {
        let dir = temp_dir("parallel-ok");
        let partial = dir.join("model.partial");
        let payload: Vec<u8> = (0u8..=255).cycle().take(1024).collect();
        let prefix = 128usize;
        std::fs::write(&partial, &payload[..prefix]).unwrap();

        let (url, _server) =
            spawn_mock_range_server(payload.clone(), Some(r#""v1-strong""#.into()), false);
        let dl = Download {
            url: &url,
            user_agent: "soor-test",
            size: Some(payload.len() as u64),
            canceled: None,
        };
        let mut last = 0u64;
        let done = try_parallel_download(
            &dl,
            &partial,
            prefix as u64,
            payload.len() as u64,
            4,
            &|| false,
            &mut |n| last = n,
            |_| {
                super::super::loopback_agent(|c| {
                    c.https_only(false)
                        .timeout_recv_response(Some(Duration::from_secs(5)))
                        .timeout_recv_body(Some(Duration::from_secs(5)))
                })
            },
        )
        .unwrap();

        assert!(done);
        assert_eq!(last, payload.len() as u64);
        assert_eq!(std::fs::read(&partial).unwrap(), payload);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parallel_download_skips_when_etag_weak_or_missing() {
        for etag in [None, Some(r#"W/"weak""#.to_owned())] {
            let dir = temp_dir("parallel-skip");
            let partial = dir.join("model.partial");
            let payload = vec![42u8; 512];
            let (url, _server) = spawn_mock_range_server(payload.clone(), etag, false);
            let dl = Download {
                url: &url,
                user_agent: "soor-test",
                size: Some(payload.len() as u64),
                canceled: None,
            };
            let done = try_parallel_download(
                &dl,
                &partial,
                0,
                payload.len() as u64,
                4,
                &|| false,
                &mut |_| {},
                |_| {
                    super::super::loopback_agent(|c| {
                        c.https_only(false)
                            .timeout_recv_response(Some(Duration::from_secs(5)))
                            .timeout_recv_body(Some(Duration::from_secs(5)))
                    })
                },
            )
            .unwrap();
            assert!(!done);
            assert!(!partial.exists());
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn parallel_download_rejects_200_if_range_mismatch() {
        let dir = temp_dir("parallel-200");
        let partial = dir.join("model.partial");
        let payload = vec![7u8; 512];
        let (url, _server) = spawn_mock_range_server(payload.clone(), Some(r#""v2""#.into()), true);
        let dl = Download {
            url: &url,
            user_agent: "soor-test",
            size: Some(payload.len() as u64),
            canceled: None,
        };
        let res = try_parallel_download(
            &dl,
            &partial,
            0,
            payload.len() as u64,
            4,
            &|| false,
            &mut |_| {},
            |_| {
                super::super::loopback_agent(|c| {
                    c.https_only(false)
                        .timeout_recv_response(Some(Duration::from_secs(5)))
                        .timeout_recv_body(Some(Duration::from_secs(5)))
                })
            },
        );
        assert!(res.is_err());
        assert!(!partial.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
