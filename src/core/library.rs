//! The pair library: manifests, pair types and slugs.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::core::wallpaper::WallpaperError;

/// The only manifest version this build reads and writes.
pub const MANIFEST_VERSION: u32 = 1;
/// File name of the manifest inside a pair folder.
pub const MANIFEST_FILE: &str = "manifest.json";

/// Errors from the library.
#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid manifest: {0}")]
    InvalidManifest(String),
    #[error("unsupported manifest version {0}")]
    UnsupportedVersion(u32),
    #[error("no pair with id {0}")]
    NotFound(String),
    #[error("image not found: {0}")]
    ImageNotFound(PathBuf),
    #[error(transparent)]
    Wallpaper(#[from] WallpaperError),
}

pub type Result<T, E = LibraryError> = std::result::Result<T, E>;

/// One stored image of a pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageEntry {
    pub file: String,
    pub original_name: String,
}

/// The `manifest.json` of a pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub created: jiff::Timestamp,
    pub light: ImageEntry,
    pub dark: ImageEntry,
    pub show_in_settings: bool,
}

impl Manifest {
    /// Parses a manifest from JSON.
    ///
    /// # Errors
    /// `InvalidManifest` if the JSON is malformed or incomplete, and
    /// `UnsupportedVersion` if `version` is not [`MANIFEST_VERSION`].
    pub fn from_json(json: &str) -> Result<Self> {
        let manifest: Self =
            serde_json::from_str(json).map_err(|e| LibraryError::InvalidManifest(e.to_string()))?;
        if manifest.version != MANIFEST_VERSION {
            return Err(LibraryError::UnsupportedVersion(manifest.version));
        }
        Ok(manifest)
    }

    /// Pretty-printed JSON.
    ///
    /// # Panics
    /// Never in practice: the manifest only holds strings, a bool and a timestamp.
    #[must_use]
    pub fn to_json(&self) -> String {
        // Serializing plain strings, bools and a timestamp cannot fail.
        serde_json::to_string_pretty(self).expect("manifest serializes")
    }
}

/// A stored pair: its manifest and the folder it lives in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub manifest: Manifest,
    pub dir: PathBuf,
}

impl Pair {
    #[must_use]
    pub fn id(&self) -> &str {
        &self.manifest.id
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.manifest.name
    }

    #[must_use]
    pub fn light_path(&self) -> PathBuf {
        self.dir.join(&self.manifest.light.file)
    }

    #[must_use]
    pub fn dark_path(&self) -> PathBuf {
        self.dir.join(&self.manifest.dark.file)
    }
}

/// Turns a name into a folder-safe slug, e.g. "Fotos de verano!" -> "fotos-de-verano".
///
/// ASCII alphanumerics are lowercased and every other run of characters becomes one '-'.
/// Leading and trailing '-' are trimmed, the result is cut to 32 chars (and trimmed of '-'
/// again). An empty result becomes "pair".
#[must_use]
pub fn slugify(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    let slug = slug.get(..32.min(slug.len())).unwrap_or(slug);
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "pair".to_owned()
    } else {
        slug.to_owned()
    }
}

/// A folder of stored pairs.
#[derive(Debug)]
pub struct Library {
    #[allow(dead_code)] // used by the methods added in later tasks
    root: PathBuf,
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"{
      "version": 1,
      "id": "alpine-3f9c2a",
      "name": "Alpine",
      "created": "2026-11-28T10:24:00Z",
      "light": { "file": "light.jpg", "original_name": "alpine-day.jpg" },
      "dark":  { "file": "dark.jpg",  "original_name": "alpine-night.jpg" },
      "show_in_settings": true
    }"#;

    #[test]
    fn manifest_round_trips() {
        let m = Manifest::from_json(EXAMPLE).unwrap();
        assert_eq!(m.id, "alpine-3f9c2a");
        assert_eq!(m.created.to_string(), "2026-11-28T10:24:00Z");
        assert_eq!(m.light.original_name, "alpine-day.jpg");
        assert!(m.show_in_settings);
        let again = Manifest::from_json(&m.to_json()).unwrap();
        assert_eq!(m, again);
        assert!(
            m.to_json()
                .contains("\"created\": \"2026-11-28T10:24:00Z\"")
        );
    }

    #[test]
    fn other_version_is_unsupported() {
        let json = EXAMPLE.replace("\"version\": 1", "\"version\": 2");
        assert!(matches!(
            Manifest::from_json(&json),
            Err(LibraryError::UnsupportedVersion(2))
        ));
    }

    #[test]
    fn invalid_json_is_invalid_manifest() {
        assert!(matches!(
            Manifest::from_json("not json"),
            Err(LibraryError::InvalidManifest(_))
        ));
    }

    #[test]
    fn pair_paths_join_dir() {
        let dir = tempfile::tempdir().unwrap();
        let pair = Pair {
            manifest: Manifest::from_json(EXAMPLE).unwrap(),
            dir: dir.path().to_path_buf(),
        };
        assert_eq!(pair.id(), "alpine-3f9c2a");
        assert_eq!(pair.name(), "Alpine");
        assert_eq!(pair.light_path(), dir.path().join("light.jpg"));
        assert_eq!(pair.dark_path(), dir.path().join("dark.jpg"));
    }

    #[test]
    fn slugify_cases() {
        assert_eq!(slugify("Alpine"), "alpine");
        assert_eq!(slugify("Fotos de verano!"), "fotos-de-verano");
        assert_eq!(slugify("  "), "pair");
        assert_eq!(slugify("Ñandú"), "and");
        let long = slugify(&"abcd ".repeat(10));
        assert!(long.len() <= 32);
        assert!(!long.ends_with('-'));
        assert_ne!(long, "");
    }
}
