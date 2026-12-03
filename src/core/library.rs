//! The pair library: manifests, pair types and slugs.

use std::fs;
use std::path::{Path, PathBuf};

use gio::glib;
use serde::{Deserialize, Serialize};

use crate::core::wallpaper::{WallpaperBackend, WallpaperError};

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
        for file in [&manifest.light.file, &manifest.dark.file] {
            if file.is_empty() || file.starts_with('.') || file.contains(['/', '\\']) {
                return Err(LibraryError::InvalidManifest(
                    "invalid image file name".to_owned(),
                ));
            }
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
    root: PathBuf,
}

fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> LibraryError + '_ {
    move |source| LibraryError::Io {
        path: path.to_path_buf(),
        source,
    }
}

fn stored_name(src: &Path, base: &str) -> String {
    match src.extension() {
        Some(ext) if !ext.is_empty() => format!("{base}.{}", ext.to_string_lossy().to_lowercase()),
        _ => base.to_owned(),
    }
}

fn file_name_lossy(src: &Path) -> String {
    src.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

impl Library {
    /// Opens (and creates) the library at `root`, removing leftover temporary folders.
    ///
    /// # Errors
    /// `Io` if the folders cannot be created or read.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let library = Self { root: root.into() };
        let pairs = library.pairs_dir();
        fs::create_dir_all(&pairs).map_err(io_err(&pairs))?;
        for entry in fs::read_dir(&pairs).map_err(io_err(&pairs))? {
            let entry = entry.map_err(io_err(&pairs))?;
            if entry.file_name().to_string_lossy().starts_with(".tmp-") {
                // Best effort: a leftover we cannot remove must not block opening.
                let _ = fs::remove_dir_all(entry.path());
            }
        }
        Ok(library)
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn pairs_dir(&self) -> PathBuf {
        self.root.join("pairs")
    }

    fn read_pair(dir: &Path) -> Result<Pair> {
        let file = dir.join(MANIFEST_FILE);
        let json = fs::read_to_string(&file).map_err(io_err(&file))?;
        let manifest = Manifest::from_json(&json)?;
        if dir
            .file_name()
            .is_none_or(|n| n.to_string_lossy() != manifest.id)
        {
            return Err(LibraryError::InvalidManifest(
                "manifest id does not match folder".to_owned(),
            ));
        }
        Ok(Pair {
            manifest,
            dir: dir.to_path_buf(),
        })
    }

    /// All valid pairs, newest first. Bad pair folders are skipped with a warning.
    ///
    /// # Errors
    /// `Io` if the pairs folder cannot be read.
    pub fn list(&self) -> Result<Vec<Pair>> {
        let pairs_dir = self.pairs_dir();
        let mut pairs = Vec::new();
        for entry in fs::read_dir(&pairs_dir).map_err(io_err(&pairs_dir))? {
            let entry = entry.map_err(io_err(&pairs_dir))?;
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            match Self::read_pair(&path) {
                Ok(pair) => pairs.push(pair),
                Err(e) => glib::g_warning!("duality", "skipping pair {}: {e}", path.display()),
            }
        }
        pairs.sort_by_key(|p| std::cmp::Reverse(p.manifest.created));
        Ok(pairs)
    }

    /// Looks up a pair by id.
    ///
    /// # Errors
    /// `NotFound` for unknown or malformed ids, other errors if the manifest is unreadable.
    pub fn get(&self, id: &str) -> Result<Pair> {
        if id.is_empty() || id.starts_with('.') || id.contains(['/', '\\']) {
            return Err(LibraryError::NotFound(id.to_owned()));
        }
        let dir = self.pairs_dir().join(id);
        if !dir.is_dir() {
            return Err(LibraryError::NotFound(id.to_owned()));
        }
        Self::read_pair(&dir)
    }

    /// Copies both images into a new pair folder and returns the stored pair.
    ///
    /// # Errors
    /// `ImageNotFound` if a source is not a file, `Io` on any file-system failure.
    pub fn add(&self, name: &str, light_src: &Path, dark_src: &Path) -> Result<Pair> {
        for src in [light_src, dark_src] {
            if !src.is_file() {
                return Err(LibraryError::ImageNotFound(src.to_path_buf()));
            }
        }
        let pairs_dir = self.pairs_dir();
        let slug = slugify(name);
        let id = loop {
            let id = format!("{slug}-{:06x}", glib::random_int() & 0xFF_FFFF);
            if !pairs_dir.join(&id).exists() && !pairs_dir.join(format!(".tmp-{id}")).exists() {
                break id;
            }
        };
        let tmp = pairs_dir.join(format!(".tmp-{id}"));
        // Failing here means the folder is not ours: leave it alone.
        fs::create_dir(&tmp).map_err(io_err(&tmp))?;
        let result = Self::write_pair(&pairs_dir, &tmp, &id, name, light_src, dark_src);
        if result.is_err() {
            let _ = fs::remove_dir_all(&tmp);
        }
        result
    }

    fn write_pair(
        pairs_dir: &Path,
        tmp: &Path,
        id: &str,
        name: &str,
        light_src: &Path,
        dark_src: &Path,
    ) -> Result<Pair> {
        let light_file = stored_name(light_src, "light");
        let dark_file = stored_name(dark_src, "dark");
        for (src, file) in [(light_src, &light_file), (dark_src, &dark_file)] {
            let dest = tmp.join(file);
            fs::copy(src, &dest).map_err(io_err(&dest))?;
        }
        let name = name.trim();
        let name = if name.is_empty() {
            light_src
                .file_stem()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
        } else {
            name.to_owned()
        };
        let manifest = Manifest {
            version: MANIFEST_VERSION,
            id: id.to_owned(),
            name,
            created: jiff::Timestamp::now(),
            light: ImageEntry {
                file: light_file,
                original_name: file_name_lossy(light_src),
            },
            dark: ImageEntry {
                file: dark_file,
                original_name: file_name_lossy(dark_src),
            },
            show_in_settings: true,
        };
        let manifest_path = tmp.join(MANIFEST_FILE);
        fs::write(&manifest_path, manifest.to_json()).map_err(io_err(&manifest_path))?;
        let dir = pairs_dir.join(id);
        fs::rename(tmp, &dir).map_err(io_err(&dir))?;
        Ok(Pair { manifest, dir })
    }

    /// Deletes a pair's folder.
    ///
    /// # Errors
    /// `NotFound` for unknown ids, `Io` on file-system failure.
    pub fn remove(&self, id: &str) -> Result<()> {
        let pair = self.get(id)?;
        let trash = self.pairs_dir().join(format!(".tmp-rm-{id}"));
        if trash.exists() {
            let _ = fs::remove_dir_all(&trash);
        }
        fs::rename(&pair.dir, &trash).map_err(io_err(&trash))?;
        fs::remove_dir_all(&trash).map_err(io_err(&trash))
    }

    /// Sets a pair as the current wallpaper (light and dark).
    ///
    /// # Errors
    /// `NotFound` for unknown ids, `Wallpaper` if the backend fails.
    pub fn apply(&self, id: &str, backend: &dyn WallpaperBackend) -> Result<()> {
        let pair = self.get(id)?;
        backend.apply(&pair.light_path(), &pair.dark_path())?;
        Ok(())
    }

    /// The id of the pair whose light AND dark paths equal `backend.current()`, if any.
    ///
    /// # Errors
    /// `Wallpaper` if the backend cannot be read, `Io` if the pairs folder cannot be read.
    pub fn applied(&self, backend: &dyn WallpaperBackend) -> Result<Option<String>> {
        let (light, dark) = backend.current()?;
        for pair in self.list()? {
            if Some(pair.light_path()) == light && Some(pair.dark_path()) == dark {
                return Ok(Some(pair.id().to_owned()));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::wallpaper::MemoryBackend;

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

    fn src(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        fs::write(&p, b"img").unwrap();
        p
    }

    fn write_manifest(lib: &Library, id: &str, created: &str, version: u32) {
        let dir = lib.pairs_dir().join(id);
        fs::create_dir_all(&dir).unwrap();
        let json = EXAMPLE
            .replace("alpine-3f9c2a", id)
            .replace("2026-11-28T10:24:00Z", created)
            .replace("\"version\": 1", &format!("\"version\": {version}"));
        fs::write(dir.join(MANIFEST_FILE), json).unwrap();
    }

    fn open_tmp() -> (tempfile::TempDir, Library) {
        let td = tempfile::tempdir().unwrap();
        let lib = Library::open(td.path().join("lib")).unwrap();
        (td, lib)
    }

    #[test]
    fn add_creates_files_with_lowercase_extensions() {
        let (td, lib) = open_tmp();
        let l = src(td.path(), "a.JPG");
        let d = src(td.path(), "b.png");
        let pair = lib.add(" Alpine ", &l, &d).unwrap();
        assert_eq!(pair.name(), "Alpine");
        assert!(pair.id().starts_with("alpine-"));
        assert_eq!(pair.dir, lib.pairs_dir().join(pair.id()));
        assert!(pair.dir.join("manifest.json").is_file());
        assert!(pair.dir.join("light.jpg").is_file());
        assert!(pair.dir.join("dark.png").is_file());
        assert_eq!(pair.manifest.light.original_name, "a.JPG");
        assert_eq!(lib.get(pair.id()).unwrap(), pair);
    }

    #[test]
    fn add_empty_name_uses_light_stem() {
        let (td, lib) = open_tmp();
        let l = src(td.path(), "sunrise.jpg");
        let d = src(td.path(), "night.jpg");
        assert_eq!(lib.add("  ", &l, &d).unwrap().name(), "sunrise");
    }

    #[test]
    fn list_is_newest_first() {
        let (_td, lib) = open_tmp();
        write_manifest(&lib, "old", "2026-01-01T00:00:00Z", 1);
        write_manifest(&lib, "new", "2026-06-01T00:00:00Z", 1);
        let ids: Vec<_> = lib
            .list()
            .unwrap()
            .iter()
            .map(|p| p.id().to_owned())
            .collect();
        assert_eq!(ids, ["new", "old"]);
    }

    #[test]
    fn list_skips_bad_pairs() {
        let (_td, lib) = open_tmp();
        write_manifest(&lib, "good", "2026-01-01T00:00:00Z", 1);
        write_manifest(&lib, "v2", "2026-01-01T00:00:00Z", 2);
        let bad = lib.pairs_dir().join("bad");
        fs::create_dir_all(&bad).unwrap();
        fs::write(bad.join(MANIFEST_FILE), "not json").unwrap();
        fs::write(lib.pairs_dir().join("file.txt"), "x").unwrap();
        let pairs = lib.list().unwrap();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].id(), "good");
    }

    #[test]
    fn get_unknown_is_not_found() {
        let (_td, lib) = open_tmp();
        assert!(matches!(lib.get("nope"), Err(LibraryError::NotFound(_))));
        assert!(matches!(lib.get("../x"), Err(LibraryError::NotFound(_))));
        assert!(matches!(lib.get(".."), Err(LibraryError::NotFound(_))));
        assert!(matches!(lib.get(""), Err(LibraryError::NotFound(_))));
    }

    #[test]
    fn list_skips_id_mismatch() {
        let (_td, lib) = open_tmp();
        write_manifest(&lib, "good", "2026-01-01T00:00:00Z", 1);
        let dir = lib.pairs_dir().join("other");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(MANIFEST_FILE), EXAMPLE).unwrap();
        let pairs = lib.list().unwrap();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].id(), "good");
        assert!(matches!(
            lib.get("other"),
            Err(LibraryError::InvalidManifest(m)) if m == "manifest id does not match folder"
        ));
    }

    #[test]
    fn manifest_rejects_bad_file_names() {
        for bad in ["../x.jpg", "/etc/x.jpg", ".hidden", "", "a\\b.jpg"] {
            let json = EXAMPLE.replace("\"light.jpg\"", &format!("{bad:?}"));
            assert!(
                matches!(
                    Manifest::from_json(&json),
                    Err(LibraryError::InvalidManifest(_))
                ),
                "{bad}"
            );
        }
    }

    #[test]
    fn get_dot_prefixed_is_not_found() {
        let (_td, lib) = open_tmp();
        fs::create_dir_all(lib.pairs_dir().join(".tmp-rm-x")).unwrap();
        assert!(matches!(
            lib.get(".tmp-rm-x"),
            Err(LibraryError::NotFound(_))
        ));
    }

    #[test]
    fn remove_clears_stale_trash() {
        let (td, lib) = open_tmp();
        let pair = lib
            .add("x", &src(td.path(), "a.jpg"), &src(td.path(), "b.jpg"))
            .unwrap();
        let trash = lib.pairs_dir().join(format!(".tmp-rm-{}", pair.id()));
        fs::create_dir_all(&trash).unwrap();
        fs::write(trash.join("junk"), "x").unwrap();
        lib.remove(pair.id()).unwrap();
        assert!(!trash.exists());
        assert!(!pair.dir.exists());
    }

    #[test]
    fn empty_extension_is_no_extension() {
        let (td, lib) = open_tmp();
        let pair = lib
            .add("x", &src(td.path(), "foo."), &src(td.path(), "bar.png"))
            .unwrap();
        assert_eq!(pair.manifest.light.file, "light");
        assert!(pair.dir.join("light").is_file());
    }

    #[test]
    fn remove_deletes_folder() {
        let (td, lib) = open_tmp();
        let l = src(td.path(), "a.jpg");
        let d = src(td.path(), "b.jpg");
        let pair = lib.add("x", &l, &d).unwrap();
        lib.remove(pair.id()).unwrap();
        assert!(!pair.dir.exists());
        assert_eq!(lib.list().unwrap().len(), 0);
        assert!(matches!(
            lib.remove(pair.id()),
            Err(LibraryError::NotFound(_))
        ));
    }

    #[test]
    fn add_missing_source_leaves_no_tmp() {
        let (td, lib) = open_tmp();
        let l = src(td.path(), "a.jpg");
        let missing = td.path().join("missing.jpg");
        assert!(matches!(
            lib.add("x", &l, &missing),
            Err(LibraryError::ImageNotFound(p)) if p == missing
        ));
        assert_eq!(fs::read_dir(lib.pairs_dir()).unwrap().count(), 0);
    }

    #[test]
    fn open_removes_tmp_folders() {
        let td = tempfile::tempdir().unwrap();
        let pairs = td.path().join("pairs");
        fs::create_dir_all(pairs.join(".tmp-abc")).unwrap();
        let lib = Library::open(td.path()).unwrap();
        assert!(!pairs.join(".tmp-abc").exists());
        assert_eq!(lib.root(), td.path());
    }

    #[test]
    fn apply_then_applied_returns_id() {
        let (td, lib) = open_tmp();
        let pair = lib
            .add("x", &src(td.path(), "a.jpg"), &src(td.path(), "b.jpg"))
            .unwrap();
        let backend = MemoryBackend::new();
        lib.apply(pair.id(), &backend).unwrap();
        assert_eq!(lib.applied(&backend).unwrap().as_deref(), Some(pair.id()));
    }

    #[test]
    fn applied_on_empty_backend_is_none() {
        let (_td, lib) = open_tmp();
        let backend = MemoryBackend::new();
        assert_eq!(lib.applied(&backend).unwrap(), None);
    }

    #[test]
    fn applied_is_none_after_remove() {
        let (td, lib) = open_tmp();
        let pair = lib
            .add("x", &src(td.path(), "a.jpg"), &src(td.path(), "b.jpg"))
            .unwrap();
        let backend = MemoryBackend::new();
        lib.apply(pair.id(), &backend).unwrap();
        lib.remove(pair.id()).unwrap();
        assert_eq!(lib.applied(&backend).unwrap(), None);
    }

    #[test]
    fn apply_unknown_is_not_found() {
        let (_td, lib) = open_tmp();
        let backend = MemoryBackend::new();
        assert!(matches!(
            lib.apply("nope", &backend),
            Err(LibraryError::NotFound(_))
        ));
    }
}
