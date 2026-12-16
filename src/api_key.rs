//! Separate from settings exports, debug formatting, and CLI inspection.
//! Bind a cleanup key to the endpoint it was saved for.
use std::path::PathBuf;

#[derive(Clone, Copy)]
pub(crate) enum Key {
    Scribe,
    Cleanup,
}

impl Key {
    fn path(self) -> Option<PathBuf> {
        Some(
            crate::app_paths::support_dir()
                .ok()?
                .join("private")
                .join(match self {
                    Self::Scribe => "scribe.key",
                    Self::Cleanup => "cleanup.key",
                }),
        )
    }

    pub fn save(self, endpoint: &str, value: &str) -> bool {
        let Some(path) = self.path() else {
            return false;
        };
        let value = value.trim();
        if value.is_empty()
            || value.len() > 4096
            || !value.bytes().all(|b| b.is_ascii_graphic())
            || endpoint.contains(['\n', '\r'])
        {
            return false;
        }
        crate::app_paths::create_private_dir(path.parent().unwrap()).is_ok()
            && crate::durable::write_private(&path, format!("{endpoint}\n{value}").as_bytes())
                .is_ok()
    }

    pub fn remove(self) -> bool {
        self.path()
            .is_some_and(|path| !path.exists() || std::fs::remove_file(path).is_ok())
    }

    pub fn read(self) -> Option<String> {
        self.for_endpoint("")
    }

    pub fn for_endpoint(self, endpoint: &str) -> Option<String> {
        let data = std::fs::read_to_string(self.path()?).ok()?;
        let (bound, key) = data.split_once('\n')?;
        (bound == endpoint && !key.is_empty()).then(|| key.to_owned())
    }
}
