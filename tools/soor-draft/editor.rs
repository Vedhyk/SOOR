//! Local editor for an unsubmitted Antigravity CLI draft. No model calls.
#[path = "../../src/khmer_spacing.rs"]
mod khmer_spacing;

use std::{env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let Some(path) = args.next().map(PathBuf::from) else {
        return Err(io::Error::other("Expected a draft file"));
    };
    if args.next().is_some() || !path.symlink_metadata()?.is_file() {
        return Err(io::Error::other("Expected a single regular draft file"));
    }
    let draft = fs::read_to_string(&path)?;
    if draft.trim().is_empty() {
        return Err(io::Error::other("Empty draft, clipboard unchanged"));
    }
    let normalized = khmer_spacing::normalize(draft.clone());
    if draft != normalized {
        fs::write(path, normalized)?;
    }
    Ok(())
}
