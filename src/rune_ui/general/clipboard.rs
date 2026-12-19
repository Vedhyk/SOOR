#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(in crate::rune_ui) fn copy_clipboard_text(text: String) -> Result<(), String> {
    arboard::Clipboard::new()
        .and_then(|mut cb| cb.set_text(text))
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "linux")]
pub(in crate::rune_ui) fn copy_clipboard_text(text: String) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let candidates: &[(&str, &[&str])] = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        &[
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
        ]
    } else {
        &[
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
            ("wl-copy", &[]),
        ]
    };

    let mut last_err = String::from("no clipboard tool found (install wl-clipboard or xclip)");
    for (cmd, args) in candidates {
        let mut child = match Command::new(cmd)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(err) => {
                last_err = format!("{cmd}: {err}");
                continue;
            }
        };
        if let Some(mut stdin) = child.stdin.take() {
            if let Err(err) = stdin.write_all(text.as_bytes()) {
                last_err = format!("{cmd}: {err}");
                let _ = child.wait();
                continue;
            }
        }
        match child.wait() {
            Ok(status) if status.success() => return Ok(()),
            Ok(status) => last_err = format!("{cmd} exited with {status}"),
            Err(err) => last_err = format!("{cmd}: {err}"),
        }
    }
    Err(last_err)
}

pub(in crate::rune_ui) fn write_clipboard_text(text: String) {
    let _ = copy_clipboard_text(text);
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(in crate::rune_ui) fn read_clipboard_text() -> Option<String> {
    arboard::Clipboard::new()
        .ok()
        .and_then(|mut cb| cb.get_text().ok())
}

#[cfg(target_os = "linux")]
pub(in crate::rune_ui) fn read_clipboard_text() -> Option<String> {
    let selection = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        crate::linux::clipboard::Selection::Wayland.current()
    } else {
        crate::linux::clipboard::Selection::X11 {
            transcript_owner: 0,
        }
    };
    selection.text().ok().flatten()
}
