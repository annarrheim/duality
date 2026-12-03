//! Setting and reading the GNOME wallpaper (light and dark variants).

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use gio::prelude::*;

/// `GSettings` schema that holds the wallpaper keys.
pub const BACKGROUND_SCHEMA: &str = "org.gnome.desktop.background";

const KEY_LIGHT: &str = "picture-uri";
const KEY_DARK: &str = "picture-uri-dark";

/// Errors from the wallpaper backends.
#[derive(Debug, thiserror::Error)]
pub enum WallpaperError {
    #[error("image not found: {0}")]
    ImageNotFound(PathBuf),
    #[error("GSettings schema {0} is not installed")]
    SchemaMissing(&'static str),
    #[error("could not write wallpaper settings: {0}")]
    Write(String),
}

pub type Result<T, E = WallpaperError> = std::result::Result<T, E>;

/// `file://` URI for a path; percent-encodes spaces and non-ASCII.
#[must_use]
pub fn path_to_uri(path: &Path) -> String {
    gio::File::for_path(path).uri().to_string()
}

/// Inverse of [`path_to_uri`]; `None` for empty strings and non-`file://` URIs.
#[must_use]
pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    if uri.is_empty() {
        return None;
    }
    gio::File::for_uri(uri).path()
}

/// Something that can set and read the light/dark wallpaper pair.
pub trait WallpaperBackend {
    /// Sets the light and dark wallpapers.
    ///
    /// # Errors
    /// `ImageNotFound` if either path is not a file (light is checked first),
    /// or `Write` if the settings could not be written.
    fn apply(&self, light: &Path, dark: &Path) -> Result<()>;

    /// Returns the current light and dark wallpaper paths.
    ///
    /// # Errors
    /// Backend specific failures.
    fn current(&self) -> Result<(Option<PathBuf>, Option<PathBuf>)>;

    /// Returns the raw `picture-uri` and `picture-uri-dark` values.
    ///
    /// # Errors
    /// Backend specific failures.
    fn current_uris(&self) -> Result<(String, String)>;

    /// Writes the raw values with no file checks (exact undo).
    ///
    /// # Errors
    /// `Write` if the settings could not be written.
    fn set_uris(&self, light: &str, dark: &str) -> Result<()>;
}

fn check_files(light: &Path, dark: &Path) -> Result<()> {
    for p in [light, dark] {
        if !p.is_file() {
            return Err(WallpaperError::ImageNotFound(p.to_path_buf()));
        }
    }
    Ok(())
}

/// Backend that writes to the real GNOME `GSettings`.
pub struct GSettingsBackend {
    settings: gio::Settings,
}

impl GSettingsBackend {
    /// Opens the background settings.
    ///
    /// # Errors
    /// `SchemaMissing` if the schema is not installed.
    pub fn new() -> Result<Self> {
        let found = gio::SettingsSchemaSource::default()
            .and_then(|source| source.lookup(BACKGROUND_SCHEMA, true));
        if found.is_none() {
            return Err(WallpaperError::SchemaMissing(BACKGROUND_SCHEMA));
        }
        Ok(Self {
            settings: gio::Settings::new(BACKGROUND_SCHEMA),
        })
    }
}

impl WallpaperBackend for GSettingsBackend {
    fn apply(&self, light: &Path, dark: &Path) -> Result<()> {
        check_files(light, dark)?;
        self.set_uris(&path_to_uri(light), &path_to_uri(dark))
    }

    fn current(&self) -> Result<(Option<PathBuf>, Option<PathBuf>)> {
        Ok((
            uri_to_path(&self.settings.string(KEY_LIGHT)),
            uri_to_path(&self.settings.string(KEY_DARK)),
        ))
    }

    fn current_uris(&self) -> Result<(String, String)> {
        Ok((
            self.settings.string(KEY_LIGHT).to_string(),
            self.settings.string(KEY_DARK).to_string(),
        ))
    }

    fn set_uris(&self, light: &str, dark: &str) -> Result<()> {
        for key in [KEY_LIGHT, KEY_DARK] {
            if !self.settings.is_writable(key) {
                return Err(WallpaperError::Write(format!(
                    "the {key} setting is locked"
                )));
            }
        }
        self.settings.delay();
        let result = self
            .settings
            .set_string(KEY_LIGHT, light)
            .and_then(|()| self.settings.set_string(KEY_DARK, dark));
        if let Err(err) = result {
            self.settings.revert();
            return Err(WallpaperError::Write(err.to_string()));
        }
        self.settings.apply();
        // Flush to dconf now, so short-lived processes (the CLI) don't exit before the write.
        gio::Settings::sync();
        Ok(())
    }
}

/// In-memory backend for tests.
#[derive(Default)]
pub struct MemoryBackend {
    state: RefCell<(String, String)>,
    fail: bool,
}

impl MemoryBackend {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A backend whose `apply` always returns `Write("simulated failure")`.
    #[must_use]
    pub fn failing() -> Self {
        Self {
            fail: true,
            ..Self::default()
        }
    }
}

impl WallpaperBackend for MemoryBackend {
    fn apply(&self, light: &Path, dark: &Path) -> Result<()> {
        check_files(light, dark)?;
        if self.fail {
            return Err(WallpaperError::Write("simulated failure".to_string()));
        }
        *self.state.borrow_mut() = (path_to_uri(light), path_to_uri(dark));
        Ok(())
    }

    fn current(&self) -> Result<(Option<PathBuf>, Option<PathBuf>)> {
        let state = self.state.borrow();
        Ok((uri_to_path(&state.0), uri_to_path(&state.1)))
    }

    fn current_uris(&self) -> Result<(String, String)> {
        Ok(self.state.borrow().clone())
    }

    fn set_uris(&self, light: &str, dark: &str) -> Result<()> {
        if self.fail {
            return Err(WallpaperError::Write("simulated failure".to_string()));
        }
        *self.state.borrow_mut() = (light.to_string(), dark.to_string());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_files() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let l = dir.path().join("light.jpg");
        let d = dir.path().join("dark.jpg");
        std::fs::write(&l, b"x").unwrap();
        std::fs::write(&d, b"x").unwrap();
        (dir, l, d)
    }

    #[test]
    fn path_to_uri_encodes_and_round_trips() {
        let p = Path::new("/tmp/a b/á.jpg");
        let uri = path_to_uri(p);
        assert_eq!(uri, "file:///tmp/a%20b/%C3%A1.jpg");
        assert_eq!(uri_to_path(&uri), Some(p.to_path_buf()));
    }

    #[test]
    fn uri_to_path_rejects_empty_and_non_file() {
        assert_eq!(uri_to_path(""), None);
        assert_eq!(uri_to_path("http://example.com/a.jpg"), None);
    }

    #[test]
    fn memory_backend_apply_then_current() {
        let (_dir, l, d) = two_files();
        let b = MemoryBackend::new();
        assert_eq!(b.current().unwrap(), (None, None));
        b.apply(&l, &d).unwrap();
        assert_eq!(b.current().unwrap(), (Some(l), Some(d)));
    }

    #[test]
    fn apply_missing_files_is_image_not_found() {
        let (dir, l, d) = two_files();
        let missing = dir.path().join("missing.jpg");
        let b = MemoryBackend::new();
        assert!(matches!(
            b.apply(&missing, &d),
            Err(WallpaperError::ImageNotFound(p)) if p == missing
        ));
        assert!(matches!(
            b.apply(&l, &missing),
            Err(WallpaperError::ImageNotFound(p)) if p == missing
        ));
        assert_eq!(b.current().unwrap(), (None, None));
    }

    #[test]
    fn failing_backend_returns_write() {
        let (_dir, l, d) = two_files();
        assert!(matches!(
            MemoryBackend::failing().apply(&l, &d),
            Err(WallpaperError::Write(_))
        ));
    }

    #[test]
    fn memory_backend_uris_round_trip() {
        let b = MemoryBackend::new();
        assert_eq!(b.current_uris().unwrap(), (String::new(), String::new()));
        b.set_uris("resource:///x", "").unwrap();
        assert_eq!(
            b.current_uris().unwrap(),
            ("resource:///x".to_string(), String::new())
        );
        assert_eq!(b.current().unwrap().1, None);
        assert!(matches!(
            MemoryBackend::failing().set_uris("a", "b"),
            Err(WallpaperError::Write(_))
        ));
    }

    #[test]
    fn apply_stores_file_uris() {
        let (_dir, l, d) = two_files();
        let b = MemoryBackend::new();
        b.apply(&l, &d).unwrap();
        assert_eq!(
            b.current_uris().unwrap(),
            (path_to_uri(&l), path_to_uri(&d))
        );
        assert!(b.current_uris().unwrap().0.starts_with("file://"));
    }
}
