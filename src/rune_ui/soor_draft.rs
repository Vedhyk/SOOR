#![allow(dead_code)]
//! Open the visible setup session. The shortcut widget owns a separate draft.
use std::path::{Path, PathBuf};

fn companion(executable: &Path) -> Option<PathBuf> {
    let contents = executable.parent()?.parent()?;
    let nested = contents.join("Helpers/SOOR Draft.app");
    if nested.join("Contents/MacOS/SoorDraft").is_file() {
        return Some(nested);
    }
    let sibling = contents.parent()?.parent()?.join("SOOR Draft.app");
    sibling
        .join("Contents/MacOS/SoorDraft")
        .is_file()
        .then_some(sibling)
}

pub(super) fn open() -> bool {
    let Some(app) = std::env::current_exe().ok().as_deref().and_then(companion) else {
        return false;
    };
    crate::desktop::background_process::command("/usr/bin/open")
        .arg(app)
        .status()
        .is_ok_and(|status| status.success())
}
