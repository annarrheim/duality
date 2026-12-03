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
            .set_string(KEY_LIGHT, &path_to_uri(light))
            .and_then(|()| self.settings.set_string(KEY_DARK, &path_to_uri(dark)));
        if let Err(err) = result {
            self.settings.revert();
            return Err(WallpaperError::Write(err.to_string()));
        }
        self.settings.apply();
        // Flush to dconf now, so short-lived processes (the CLI) don't exit before the write.
        gio::Settings::sync();
        Ok(())
    }

    fn current(&self) -> Result<(Option<PathBuf>, Option<PathBuf>)> {
        Ok((
            uri_to_path(&self.settings.string(KEY_LIGHT)),
            uri_to_path(&self.settings.string(KEY_DARK)),
        ))
    }
}

/// In-memory backend for tests.
#[derive(Default)]
pub struct MemoryBackend {
    state: RefCell<(Option<PathBuf>, Option<PathBuf>)>,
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
        *self.state.borrow_mut() = (Some(light.to_path_buf()), Some(dark.to_path_buf()));
        Ok(())
    }

    fn current(&self) -> Result<(Option<PathBuf>, Option<PathBuf>)> {
        Ok(self.state.borrow().clone())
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
}
