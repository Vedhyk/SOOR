//! Loopback TCP PCM server for `ANTIGRAVITY_MIC` (`127.0.0.1:<port>`).
//!
//! Sends raw 16 kHz mono 16-bit signed little-endian PCM (`s16le`, 32,000 B/s,
//! no header) so `SOOR Draft` / `agy` can consume SOOR's pre-roll and live
//! capture without opening a second cold microphone stream.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub(crate) const SAMPLE_RATE: usize = 16_000;
pub(crate) const BYTES_PER_SAMPLE: usize = 2; // s16le mono
pub(crate) const BYTES_PER_SEC: usize = SAMPLE_RATE * BYTES_PER_SAMPLE; // 32,000 B/s
/// Cap pre-roll buffering at 4 seconds (128,000 bytes) to bound memory.
pub(crate) const MAX_BUFFER_BYTES: usize = BYTES_PER_SEC * 4;

const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(10);
const FLUSH_WRITE_TIMEOUT: Duration = Duration::from_millis(200);

/// Converts clamped `[-1.0, 1.0]` `f32` samples into signed 16-bit little-endian PCM.
pub(crate) fn f32_to_s16le(samples: &[f32], out: &mut Vec<u8>) {
    out.reserve(samples.len().saturating_mul(BYTES_PER_SAMPLE));
    for &sample in samples {
        let clamped = if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let value = (clamped * i16::MAX as f32).round() as i16;
        out.extend_from_slice(&value.to_le_bytes());
    }
}

struct PcmRing {
    buf: VecDeque<u8>,
    max_bytes: usize,
}

impl PcmRing {
    fn new(max_bytes: usize) -> Self {
        Self {
            buf: VecDeque::with_capacity(max_bytes.min(16 * 1024)),
            max_bytes,
        }
    }

    fn push(&mut self, bytes: &[u8]) {
        if bytes.is_empty() || self.max_bytes == 0 {
            return;
        }
        if bytes.len() >= self.max_bytes {
            self.buf.clear();
            let start = bytes.len() - self.max_bytes;
            self.buf.extend(&bytes[start..]);
            return;
        }
        let overflow = (self.buf.len() + bytes.len()).saturating_sub(self.max_bytes);
        if overflow > 0 {
            self.buf.drain(..overflow);
        }
        self.buf.extend(bytes);
    }

    fn take_all(&mut self) -> Vec<u8> {
        self.buf.drain(..).collect()
    }

    fn clear(&mut self) {
        self.buf.clear();
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.buf.len()
    }
}

struct Shared {
    // Lock order: always `clients` before `ring` to prevent deadlocks and
    // preserve exact byte ordering between pre-roll flush and live writes.
    clients: Mutex<Vec<TcpStream>>,
    ring: Mutex<PcmRing>,
    stop: AtomicBool,
    pre_roll_bytes: AtomicU64,
    live_bytes_sent: AtomicU64,
    bytes_dropped: AtomicU64,
    lock_misses: AtomicU64,
}

pub(crate) struct MicServer {
    addr: SocketAddr,
    shared: Arc<Shared>,
    accept_thread: Option<JoinHandle<()>>,
}

impl MicServer {
    pub(crate) fn start() -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        listener.set_nonblocking(true)?;

        let shared = Arc::new(Shared {
            clients: Mutex::new(Vec::new()),
            ring: Mutex::new(PcmRing::new(MAX_BUFFER_BYTES)),
            stop: AtomicBool::new(false),
            pre_roll_bytes: AtomicU64::new(0),
            live_bytes_sent: AtomicU64::new(0),
            bytes_dropped: AtomicU64::new(0),
            lock_misses: AtomicU64::new(0),
        });
        let thread_shared = Arc::clone(&shared);
        let accept_thread = thread::Builder::new()
            .name("agy-mic-server".into())
            .spawn(move || accept_loop(listener, thread_shared))?;

        Ok(Self {
            addr,
            shared,
            accept_thread: Some(accept_thread),
        })
    }

    pub(crate) fn addr(&self) -> String {
        self.addr.to_string()
    }

    pub(crate) fn stats(&self) -> (u64, u64, u64, u64) {
        (
            self.shared.pre_roll_bytes.load(Ordering::Relaxed),
            self.shared.live_bytes_sent.load(Ordering::Relaxed),
            self.shared.bytes_dropped.load(Ordering::Relaxed),
            self.shared.lock_misses.load(Ordering::Relaxed),
        )
    }

    /// Converts `f32` samples to `s16le` PCM and sends them non-blockingly.
    /// Drops gracefully if a lock is contended or a client socket is full so
    /// the caller's audio thread never stalls.
    pub(crate) fn push_f32(&self, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        let mut pcm = Vec::with_capacity(samples.len().saturating_mul(BYTES_PER_SAMPLE));
        f32_to_s16le(samples, &mut pcm);
        self.push_pcm_bytes(&pcm);
    }

    fn push_pcm_bytes(&self, bytes: &[u8]) {
        let Ok(mut clients) = self.shared.clients.try_lock() else {
            self.shared.lock_misses.fetch_add(1, Ordering::Relaxed);
            self.shared
                .bytes_dropped
                .fetch_add(bytes.len() as u64, Ordering::Relaxed);
            return;
        };
        if clients.is_empty() {
            if let Ok(mut ring) = self.shared.ring.try_lock() {
                ring.push(bytes);
            } else {
                self.shared.lock_misses.fetch_add(1, Ordering::Relaxed);
                self.shared
                    .bytes_dropped
                    .fetch_add(bytes.len() as u64, Ordering::Relaxed);
            }
            return;
        }
        let sent_ref = &self.shared.live_bytes_sent;
        let dropped_ref = &self.shared.bytes_dropped;
        clients.retain_mut(|stream| match stream.write(bytes) {
            Ok(n) => {
                sent_ref.fetch_add(n as u64, Ordering::Relaxed);
                if n < bytes.len() {
                    dropped_ref.fetch_add((bytes.len() - n) as u64, Ordering::Relaxed);
                }
                true
            }
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                dropped_ref.fetch_add(bytes.len() as u64, Ordering::Relaxed);
                true
            }
            Err(_) => false,
        });
    }

    /// Clears any buffered pre-roll audio so a previous dictation never leaks
    /// into the next connection.
    pub(crate) fn clear_buffer(&self) {
        if let Ok(mut ring) = self.shared.ring.lock() {
            ring.clear();
        }
    }
}

impl Drop for MicServer {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(handle) = self.accept_thread.take() {
            let _ = handle.join();
        }
        if let Ok(mut clients) = self.shared.clients.lock() {
            for client in clients.drain(..) {
                let _ = client.shutdown(Shutdown::Both);
            }
        }
    }
}

fn accept_loop(listener: TcpListener, shared: Arc<Shared>) {
    while !shared.stop.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nodelay(true);
                let _ = stream.set_write_timeout(Some(FLUSH_WRITE_TIMEOUT));

                // Hold `clients` before `ring` so pre-roll flush and live
                // streaming cannot drop or reorder a chunk.
                let Ok(mut clients) = shared.clients.lock() else {
                    continue;
                };
                let pre_roll = shared
                    .ring
                    .lock()
                    .map(|mut ring| ring.take_all())
                    .unwrap_or_default();
                if !pre_roll.is_empty() {
                    if stream.write_all(&pre_roll).is_err() {
                        continue;
                    }
                    shared
                        .pre_roll_bytes
                        .fetch_add(pre_roll.len() as u64, Ordering::Relaxed);
                }
                let _ = stream.set_nonblocking(true);
                clients.push(stream);
            }
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(ACCEPT_POLL_INTERVAL);
            }
            Err(_) => {
                thread::sleep(ACCEPT_POLL_INTERVAL);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn read_exact_with_timeout(stream: &mut TcpStream, len: usize) -> Vec<u8> {
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut buf = vec![0u8; len];
        stream.read_exact(&mut buf).unwrap();
        buf
    }

    #[test]
    fn f32_to_s16le_clamps_and_handles_non_finite() {
        let mut out = Vec::new();
        f32_to_s16le(
            &[-2.0, -1.0, 0.0, 1.0, 2.0, f32::NAN, f32::INFINITY],
            &mut out,
        );
        let decoded: Vec<i16> = out
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| i16::from_le_bytes(c))
            .collect();
        assert_eq!(decoded, vec![-32767, -32767, 0, 32767, 32767, 0, 0]);
    }

    #[test]
    fn ring_buffer_caps_at_max_and_keeps_newest() {
        let mut ring = PcmRing::new(MAX_BUFFER_BYTES);
        let first = vec![1u8; MAX_BUFFER_BYTES];
        let second = vec![2u8; 3_200];
        ring.push(&first);
        assert_eq!(ring.len(), MAX_BUFFER_BYTES);
        ring.push(&second);
        assert_eq!(ring.len(), MAX_BUFFER_BYTES);

        let all = ring.take_all();
        assert_eq!(all.len(), MAX_BUFFER_BYTES);
        assert!(all[..MAX_BUFFER_BYTES - 3_200].iter().all(|&b| b == 1));
        assert!(all[MAX_BUFFER_BYTES - 3_200..].iter().all(|&b| b == 2));
        assert_eq!(ring.len(), 0);
    }

    #[test]
    fn loopback_client_receives_pre_roll_then_live_pcm_in_order() {
        let server = MicServer::start().unwrap();
        let pre_roll_samples: Vec<f32> = (0..160).map(|i| (i as f32 / 160.0) - 0.5).collect();
        let live_samples: Vec<f32> = (0..160).map(|i| 0.5 - (i as f32 / 160.0)).collect();

        let mut expected = Vec::new();
        f32_to_s16le(&pre_roll_samples, &mut expected);
        f32_to_s16le(&live_samples, &mut expected);

        // Buffer pre-roll before client connects.
        server.push_f32(&pre_roll_samples);

        let mut client = TcpStream::connect(server.addr()).unwrap();
        // Wait until the accept thread has flushed pre-roll and registered the client.
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        while server.shared.clients.lock().unwrap().is_empty() {
            assert!(std::time::Instant::now() < deadline, "client not accepted");
            thread::sleep(Duration::from_millis(5));
        }

        // Stream live PCM after connection.
        server.push_f32(&live_samples);

        let received = read_exact_with_timeout(&mut client, expected.len());
        assert_eq!(received, expected);
    }

    #[test]
    fn clear_buffer_prevents_stale_audio_leak() {
        let server = MicServer::start().unwrap();
        let stale = vec![0.5f32; 160];
        let fresh = vec![-0.25f32; 160];

        let mut expected = Vec::new();
        f32_to_s16le(&fresh, &mut expected);

        server.push_f32(&stale);
        server.clear_buffer();
        server.push_f32(&fresh);

        let mut client = TcpStream::connect(server.addr()).unwrap();
        let received = read_exact_with_timeout(&mut client, expected.len());
        assert_eq!(received, expected);
    }
}
