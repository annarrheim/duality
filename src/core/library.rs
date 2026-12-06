//! The pair library: manifests, pair types and slugs.

use std::fs;
use std::path::{Path, PathBuf};

use gio::glib;
use serde::{Deserialize, Serialize};

use crate::core::crop;
use crate::core::gnome_props;
use crate::core::wallpaper::{WallpaperBackend, WallpaperError};

/// The highest manifest version this build reads and writes.
pub const MANIFEST_VERSION: u32 = 2;
/// The lowest manifest version this build reads.
pub const MANIFEST_VERSION_MIN: u32 = 1;
/// File name of the manifest inside a pair folder.
pub const MANIFEST_FILE: &str = "manifest.json";

/// Errors from the library.
#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error("{}", io_message(path, source))]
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
    #[error("the name can't be empty")]
    EmptyName,
    #[error(transparent)]
    Wallpaper(#[from] WallpaperError),
}

impl LibraryError {
    /// True for `Io` errors whose source kind is `PermissionDenied`.
    #[must_use]
    pub fn is_permission_denied(&self) -> bool {
        matches!(self, Self::Io { source, .. } if source.kind() == std::io::ErrorKind::PermissionDenied)
    }

    /// The path of an `Io` error, if any.
    #[must_use]
    pub fn io_path(&self) -> Option<&Path> {
        match self {
            Self::Io { path, .. } => Some(path),
            _ => None,
        }
    }
}

fn io_message(path: &Path, source: &std::io::Error) -> String {
    use std::io::ErrorKind;
    match source.kind() {
        ErrorKind::StorageFull => {
            format!("Not enough disk space to write {}", path.display())
        }
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            format!("{} isn't writable", path.display())
        }
        _ => format!("{}: {source}", path.display()),
    }
}

pub type Result<T, E = LibraryError> = std::result::Result<T, E>;

/// The crop box in pixels of the *oriented* original (same space as [`crop::Rect`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CropBox {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl From<crop::Rect> for CropBox {
    fn from(r: crop::Rect) -> Self {
        Self {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
        }
    }
}

impl From<CropBox> for crop::Rect {
    fn from(b: CropBox) -> Self {
        Self {
            x: b.x,
            y: b.y,
            w: b.w,
            h: b.h,
        }
    }
}

/// The kept original of a cropped image and the box that produced the stored file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceEntry {
    pub file: String,
    pub crop: CropBox,
}

/// One stored image of a pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageEntry {
    pub file: String,
    pub original_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceEntry>,
}

fn valid_file_name(file: &str) -> bool {
    !(file.is_empty() || file.starts_with('.') || file.contains(['/', '\\']))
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
    /// `UnsupportedVersion` if `version` is outside
    /// [`MANIFEST_VERSION_MIN`]..=[`MANIFEST_VERSION`]. Also `InvalidManifest` for a `source`
    /// in a v1 manifest, bad or repeated file names, or a bad crop box.
    pub fn from_json(json: &str) -> Result<Self> {
        let manifest: Self =
            serde_json::from_str(json).map_err(|e| LibraryError::InvalidManifest(e.to_string()))?;
        if !(MANIFEST_VERSION_MIN..=MANIFEST_VERSION).contains(&manifest.version) {
            return Err(LibraryError::UnsupportedVersion(manifest.version));
        }
        let invalid = |m: &str| Err(LibraryError::InvalidManifest(m.to_owned()));
        let mut names: Vec<&str> = Vec::new();
        for entry in [&manifest.light, &manifest.dark] {
            if !valid_file_name(&entry.file) {
                return invalid("invalid image file name");
            }
            names.push(&entry.file);
        }
        for entry in [&manifest.light, &manifest.dark] {
            let Some(source) = &entry.source else {
                continue;
            };
            if manifest.version < 2 {
                return invalid("source needs manifest version 2");
            }
            if !valid_file_name(&source.file) {
                return invalid("invalid source file name");
            }
            if names.contains(&source.file.as_str()) {
                return invalid("source file name repeated");
            }
            names.push(&source.file);
            let c = source.crop;
            if c.w < 1 || c.h < 1 || c.x < 0 || c.y < 0 {
                return invalid("invalid crop box");
            }
        }
        Ok(manifest)
    }

    /// 2 if any image has a source, else 1.
    #[must_use]
    pub fn required_version(&self) -> u32 {
        if self.light.source.is_some() || self.dark.source.is_some() {
            2
        } else {
            1
        }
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

/// Which of the two images of a pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Light,
    Dark,
}

impl Variant {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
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

    fn entry(&self, variant: Variant) -> &ImageEntry {
        match variant {
            Variant::Light => &self.manifest.light,
            Variant::Dark => &self.manifest.dark,
        }
    }

    /// The kept original of `variant`, if the manifest has one *and* the file exists.
    #[must_use]
    pub fn source_path(&self, variant: Variant) -> Option<PathBuf> {
        let path = self.dir.join(&self.entry(variant).source.as_ref()?.file);
        path.is_file().then_some(path)
    }

    /// The file the crop dialog should open: `source_path`, else the stored image.
    #[must_use]
    pub fn crop_source_path(&self, variant: Variant) -> PathBuf {
        self.source_path(variant)
            .unwrap_or_else(|| self.dir.join(&self.entry(variant).file))
    }

    /// The stored crop box when `source_path` is `Some`.
    #[must_use]
    pub fn crop_box(&self, variant: Variant) -> Option<CropBox> {
        self.source_path(variant)?;
        self.entry(variant).source.as_ref().map(|s| s.crop)
    }

    /// Sum of the sizes of the regular files in `dir`.
    ///
    /// # Errors
    /// Any I/O error from reading the folder.
    pub fn disk_size(&self) -> std::io::Result<u64> {
        let mut total = 0;
        for entry in fs::read_dir(&self.dir)? {
            let meta = entry?.metadata()?;
            if meta.is_file() {
                total += meta.len();
            }
        }
        Ok(total)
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

/// One image handed to [`Library::add_with_sources`].
#[derive(Debug, Clone, Copy)]
pub struct NewImage<'a> {
    /// The file to use as wallpaper (the cropped file if cropped).
    pub path: &'a Path,
    /// The full original to keep, and the box that made `path`.
    pub original: Option<(&'a Path, CropBox)>,
}

/// How [`Library::replace_with_crop`] treats the full original.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CropMode {
    /// Keep (or create) the original; the box is the one that made the cropped file.
    KeepOriginal(CropBox),
    /// Keep only the cropped file and remove any kept original.
    DiscardOriginal,
}

/// A folder of stored pairs.
#[derive(Debug)]
pub struct Library {
    root: PathBuf,
    gnome_props: Option<PathBuf>,
}

/// What [`Library::sync_gnome_properties`] did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub written: usize,
    pub removed: usize,
}

fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> LibraryError + '_ {
    move |source| LibraryError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Creates `path` fresh (never through an existing file or symlink) and writes `content`.
fn write_fresh(path: &Path, content: &str) -> Result<()> {
    use std::io::Write;
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(io_err(path)(e)),
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(io_err(path))?;
    file.write_all(content.as_bytes()).map_err(io_err(path))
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
        let library = Self {
            root: root.into(),
            gnome_props: None,
        };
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

    /// Sets the GNOME background-properties folder that
    /// [`sync_gnome_properties`](Self::sync_gnome_properties) maintains.
    #[must_use]
    pub fn with_gnome_properties(mut self, dir: impl Into<PathBuf>) -> Self {
        self.gnome_props = Some(dir.into());
        self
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
        let plain = |path| NewImage {
            path,
            original: None,
        };
        self.add_with_sources(name, plain(light_src), plain(dark_src))
    }

    /// Like [`add`](Self::add), and also keeps each image's full original when given.
    /// `path` is stored as `<variant>.<ext>` and the original as `<variant>-orig.<ext>`.
    ///
    /// # Errors
    /// `ImageNotFound` if a file is not a file, `Io` on any file-system failure.
    pub fn add_with_sources(
        &self,
        name: &str,
        light: NewImage<'_>,
        dark: NewImage<'_>,
    ) -> Result<Pair> {
        for src in [light.path, dark.path]
            .into_iter()
            .chain(light.original.map(|o| o.0))
            .chain(dark.original.map(|o| o.0))
        {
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
        let result = Self::write_pair(&pairs_dir, &tmp, &id, name, &light, &dark);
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
        light: &NewImage<'_>,
        dark: &NewImage<'_>,
    ) -> Result<Pair> {
        let mut entries = Vec::new();
        for (image, variant) in [(light, "light"), (dark, "dark")] {
            let file = stored_name(image.path, variant);
            let dest = tmp.join(&file);
            fs::copy(image.path, &dest).map_err(io_err(&dest))?;
            let source = match image.original {
                Some((orig, crop)) => {
                    let file = stored_name(orig, &format!("{variant}-orig"));
                    let dest = tmp.join(&file);
                    fs::copy(orig, &dest).map_err(io_err(&dest))?;
                    Some(SourceEntry { file, crop })
                }
                None => None,
            };
            entries.push(ImageEntry {
                file,
                original_name: file_name_lossy(image.path),
                source,
            });
        }
        let dark_entry = entries.pop().expect("two entries");
        let light_entry = entries.pop().expect("two entries");
        let name = name.trim();
        let name = if name.is_empty() {
            light
                .path
                .file_stem()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
        } else {
            name.to_owned()
        };
        let mut manifest = Manifest {
            version: 1,
            id: id.to_owned(),
            name,
            created: jiff::Timestamp::now(),
            light: light_entry,
            dark: dark_entry,
            show_in_settings: true,
        };
        manifest.version = manifest.required_version();
        let manifest_path = tmp.join(MANIFEST_FILE);
        fs::write(&manifest_path, manifest.to_json()).map_err(io_err(&manifest_path))?;
        let dir = pairs_dir.join(id);
        fs::rename(tmp, &dir).map_err(io_err(&dir))?;
        Ok(Pair { manifest, dir })
    }

    /// Writes the manifest atomically: a temporary file, then a rename over `manifest.json`.
    fn write_manifest(dir: &Path, manifest: &mut Manifest) -> Result<()> {
        manifest.version = manifest.required_version();
        let tmp = dir.join(".manifest.json.tmp");
        let dest = dir.join(MANIFEST_FILE);
        let result = fs::write(&tmp, manifest.to_json())
            .map_err(io_err(&tmp))
            .and_then(|()| fs::rename(&tmp, &dest).map_err(io_err(&dest)));
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result
    }

    fn update(&self, id: &str, f: impl FnOnce(&mut Manifest) -> Result<()>) -> Result<Pair> {
        let mut pair = self.get(id)?;
        f(&mut pair.manifest)?;
        Self::write_manifest(&pair.dir, &mut pair.manifest)?;
        Ok(pair)
    }

    /// Renames a pair (trimmed). The id and folder never change.
    ///
    /// # Errors
    /// `EmptyName` for an empty name, `NotFound` for unknown ids, `Io` on failure.
    pub fn rename(&self, id: &str, name: &str) -> Result<Pair> {
        let name = name.trim();
        if name.is_empty() {
            return Err(LibraryError::EmptyName);
        }
        self.update(id, |m| {
            name.clone_into(&mut m.name);
            Ok(())
        })
    }

    /// Sets whether the pair shows in GNOME Settings.
    ///
    /// # Errors
    /// `NotFound` for unknown ids, `Io` on failure.
    pub fn set_show_in_settings(&self, id: &str, show: bool) -> Result<Pair> {
        self.update(id, |m| {
            m.show_in_settings = show;
            Ok(())
        })
    }

    /// Copies `src` into `dir` under the first free name `<variant>-<n>.<ext>` (`n >= 1`),
    /// through a temporary file and a rename. Returns the new file name.
    fn copy_fresh(dir: &Path, variant: Variant, src: &Path) -> Result<String> {
        let mut n = 1_u32;
        let new_file = loop {
            let f = stored_name(src, &format!("{}-{n}", variant.as_str()));
            if dir.join(&f).symlink_metadata().is_err() {
                break f;
            }
            n += 1;
        };
        let tmp = dir.join(format!(".tmp-{new_file}"));
        let dest = dir.join(&new_file);
        if let Err(e) = fs::copy(src, &tmp) {
            let _ = fs::remove_file(&tmp);
            return Err(io_err(&tmp)(e));
        }
        if let Err(e) = fs::rename(&tmp, &dest) {
            let _ = fs::remove_file(&tmp);
            return Err(io_err(&dest)(e));
        }
        Ok(new_file)
    }

    fn entry_mut(manifest: &mut Manifest, variant: Variant) -> &mut ImageEntry {
        match variant {
            Variant::Light => &mut manifest.light,
            Variant::Dark => &mut manifest.dark,
        }
    }

    /// The entry's source, if its file exists in `dir` (a dangling record counts as none).
    fn live_source(dir: &Path, entry: &ImageEntry) -> Option<SourceEntry> {
        entry.source.clone().filter(|s| dir.join(&s.file).is_file())
    }

    /// Copies `src` into the pair under a new file name `<variant>-<n>.<ext>` (smallest free
    /// `n >= 1`), so GNOME sees a new URI, then removes the old file and any kept original.
    ///
    /// # Errors
    /// `NotFound` for unknown ids, `ImageNotFound` if `src` is not a file, `Io` on failure.
    pub fn replace_image(&self, id: &str, variant: Variant, src: &Path) -> Result<Pair> {
        let mut pair = self.get(id)?;
        if !src.is_file() {
            return Err(LibraryError::ImageNotFound(src.to_path_buf()));
        }
        // Checked before the copy: the new name may reuse a dangling source's name.
        let live_src = Self::live_source(&pair.dir, pair.entry(variant));
        let new_file = Self::copy_fresh(&pair.dir, variant, src)?;
        let dest = pair.dir.join(&new_file);
        let entry = Self::entry_mut(&mut pair.manifest, variant);
        let old_file = std::mem::replace(&mut entry.file, new_file);
        entry.original_name = file_name_lossy(src);
        entry.source = None;
        if let Err(e) = Self::write_manifest(&pair.dir, &mut pair.manifest) {
            let _ = fs::remove_file(&dest);
            return Err(e);
        }
        let _ = fs::remove_file(pair.dir.join(old_file));
        if let Some(s) = live_src {
            let _ = fs::remove_file(pair.dir.join(s.file));
        }
        Ok(pair)
    }

    /// Stores `cropped` as the new image of `variant` under a fresh `<variant>-<n>.<ext>`
    /// name. With [`CropMode::KeepOriginal`] the kept original stays (or the old stored
    /// image becomes it) with the given box; with [`CropMode::DiscardOriginal`] any kept
    /// original is removed. A dangling original record is dropped in both modes.
    ///
    /// # Errors
    /// `NotFound` for unknown ids, `ImageNotFound` if `cropped` is not a file, `Io` on
    /// failure. On error the manifest and the old files are unchanged.
    pub fn replace_with_crop(
        &self,
        id: &str,
        variant: Variant,
        cropped: &Path,
        mode: CropMode,
    ) -> Result<Pair> {
        let mut pair = self.get(id)?;
        if !cropped.is_file() {
            return Err(LibraryError::ImageNotFound(cropped.to_path_buf()));
        }
        // Checked before the copy: the new name may reuse a dangling source's name.
        let live_src = Self::live_source(&pair.dir, pair.entry(variant));
        let new_file = Self::copy_fresh(&pair.dir, variant, cropped)?;
        let dest = pair.dir.join(&new_file);
        let entry = Self::entry_mut(&mut pair.manifest, variant);
        let old_file = std::mem::replace(&mut entry.file, new_file);
        let stale = match (mode, live_src) {
            (CropMode::KeepOriginal(crop), Some(s)) => {
                entry.source = Some(SourceEntry { file: s.file, crop });
                vec![old_file]
            }
            (CropMode::KeepOriginal(crop), None) => {
                entry.source = Some(SourceEntry {
                    file: old_file,
                    crop,
                });
                Vec::new()
            }
            (CropMode::DiscardOriginal, live) => {
                entry.source = None;
                std::iter::once(old_file)
                    .chain(live.map(|s| s.file))
                    .collect()
            }
        };
        entry.original_name = file_name_lossy(cropped);
        if let Err(e) = Self::write_manifest(&pair.dir, &mut pair.manifest) {
            let _ = fs::remove_file(&dest);
            return Err(e);
        }
        for file in stale {
            let _ = fs::remove_file(pair.dir.join(file));
        }
        Ok(pair)
    }

    /// Makes the kept original of `variant` the stored image again and removes the cropped
    /// file. Without a live original the pair is returned unchanged.
    ///
    /// # Errors
    /// `NotFound` for unknown ids, `Io` on failure (the manifest and files are unchanged).
    pub fn restore_original(&self, id: &str, variant: Variant) -> Result<Pair> {
        let mut pair = self.get(id)?;
        let Some(source) = Self::live_source(&pair.dir, pair.entry(variant)) else {
            return Ok(pair);
        };
        let entry = Self::entry_mut(&mut pair.manifest, variant);
        entry.original_name.clone_from(&source.file);
        let old_file = std::mem::replace(&mut entry.file, source.file);
        entry.source = None;
        Self::write_manifest(&pair.dir, &mut pair.manifest)?;
        let _ = fs::remove_file(pair.dir.join(old_file));
        Ok(pair)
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

    /// Makes the `duality-*.xml` files in the GNOME properties folder match the pairs that
    /// show in Settings. Does nothing if no folder is configured. Files without the
    /// `duality-` prefix are never touched.
    ///
    /// # Errors
    /// `Io` (with the path) on any file-system failure, `Io` if the pairs cannot be listed.
    #[allow(clippy::case_sensitive_file_extension_comparisons)] // exact suffixes are intended
    pub fn sync_gnome_properties(&self) -> Result<SyncReport> {
        let Some(dir) = &self.gnome_props else {
            return Ok(SyncReport::default());
        };
        fs::create_dir_all(dir).map_err(io_err(dir))?;
        let mut report = SyncReport::default();
        let mut first_error = None;
        let mut desired = std::collections::HashSet::new();
        for pair in self.list()? {
            if !pair.manifest.show_in_settings {
                continue;
            }
            let name = gnome_props::file_name(pair.id());
            let content = gnome_props::render(pair.name(), &pair.light_path(), &pair.dark_path());
            let target = dir.join(&name);
            if fs::read_to_string(&target).ok().as_deref() != Some(content.as_str()) {
                let tmp = dir.join(format!("{name}.tmp"));
                match write_fresh(&tmp, &content)
                    .and_then(|()| fs::rename(&tmp, &target).map_err(io_err(&target)))
                {
                    Ok(()) => report.written += 1,
                    Err(e) => {
                        let _ = fs::remove_file(&tmp);
                        first_error.get_or_insert(e);
                    }
                }
            }
            desired.insert(name);
        }
        for entry in fs::read_dir(dir).map_err(io_err(dir))? {
            let entry = entry.map_err(io_err(dir))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(gnome_props::PREFIX)
                && (name.ends_with(".xml") || name.ends_with(".xml.tmp"))
                && !desired.contains(&name)
            {
                let Ok(file_type) = entry.file_type() else {
                    continue;
                };
                if !(file_type.is_file() || file_type.is_symlink()) {
                    continue;
                }
                let path = entry.path();
                match fs::remove_file(&path) {
                    Ok(()) => report.removed += 1,
                    Err(e) => {
                        first_error.get_or_insert(io_err(&path)(e));
                    }
                }
            }
        }
        first_error.map_or(Ok(report), Err)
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
    #[test]
    fn io_error_messages_are_friendly() {
        use std::io::{Error, ErrorKind};
        let mk = |k| {
            LibraryError::Io {
                path: PathBuf::from("/x/y"),
                source: Error::from(k),
            }
            .to_string()
        };
        assert_eq!(
            mk(ErrorKind::StorageFull),
            "Not enough disk space to write /x/y"
        );
        assert_eq!(mk(ErrorKind::PermissionDenied), "/x/y isn't writable");
        assert_eq!(mk(ErrorKind::ReadOnlyFilesystem), "/x/y isn't writable");
        assert!(mk(ErrorKind::NotFound).starts_with("/x/y: "));
    }

    use super::*;
    use crate::core::wallpaper::MemoryBackend;

    #[test]
    fn permission_denied_is_detected() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::TempDir::new().unwrap();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555)).unwrap();
        let err = Library::open(dir.path().join("lib")).err();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();
        assert!(err.expect("open must fail").is_permission_denied());
        assert!(!LibraryError::EmptyName.is_permission_denied());
        let other = LibraryError::Io {
            path: PathBuf::from("/x"),
            source: std::io::Error::from(std::io::ErrorKind::NotFound),
        };
        assert!(!other.is_permission_denied());
    }

    #[test]
    fn io_path_is_reported() {
        let err = LibraryError::Io {
            path: PathBuf::from("/x/y"),
            source: std::io::Error::from(std::io::ErrorKind::NotFound),
        };
        assert_eq!(err.io_path(), Some(Path::new("/x/y")));
        assert_eq!(LibraryError::EmptyName.io_path(), None);
    }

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
        let json = EXAMPLE.replace("\"version\": 1", "\"version\": 3");
        assert!(matches!(
            Manifest::from_json(&json),
            Err(LibraryError::UnsupportedVersion(3))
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
        write_manifest(&lib, "v3", "2026-01-01T00:00:00Z", 3);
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

    fn pair_in(td: &tempfile::TempDir, lib: &Library) -> Pair {
        lib.add("x", &src(td.path(), "a.jpg"), &src(td.path(), "b.jpg"))
            .unwrap()
    }

    #[test]
    fn rename_persists() {
        let (td, lib) = open_tmp();
        let pair = pair_in(&td, &lib);
        let renamed = lib.rename(pair.id(), "  New  ").unwrap();
        assert_eq!(renamed.name(), "New");
        let lib2 = Library::open(lib.root()).unwrap();
        assert_eq!(lib2.get(pair.id()).unwrap().name(), "New");
        assert_eq!(lib2.get(pair.id()).unwrap().dir, pair.dir);
    }

    #[test]
    fn rename_empty_is_error() {
        let (td, lib) = open_tmp();
        let pair = pair_in(&td, &lib);
        assert!(matches!(
            lib.rename(pair.id(), "   "),
            Err(LibraryError::EmptyName)
        ));
        assert_eq!(lib.get(pair.id()).unwrap().name(), "x");
    }

    #[test]
    fn show_in_settings_persists() {
        let (td, lib) = open_tmp();
        let pair = pair_in(&td, &lib);
        assert!(pair.manifest.show_in_settings);
        lib.set_show_in_settings(pair.id(), false).unwrap();
        let lib2 = Library::open(lib.root()).unwrap();
        assert!(!lib2.get(pair.id()).unwrap().manifest.show_in_settings);
    }

    #[test]
    fn replace_uses_new_names() {
        let (td, lib) = open_tmp();
        let pair = pair_in(&td, &lib);
        let new = src(td.path(), "new.PNG");
        let p1 = lib.replace_image(pair.id(), Variant::Light, &new).unwrap();
        assert_eq!(p1.manifest.light.file, "light-1.png");
        assert_eq!(p1.manifest.light.original_name, "new.PNG");
        assert!(p1.dir.join("light-1.png").is_file());
        assert!(!p1.dir.join("light.jpg").exists());
        assert_eq!(lib.get(pair.id()).unwrap(), p1);
        let p2 = lib.replace_image(pair.id(), Variant::Light, &new).unwrap();
        assert_eq!(p2.manifest.light.file, "light-2.png");
        assert!(!p2.dir.join("light-1.png").exists());
        assert_eq!(p2.manifest.dark.file, "dark.jpg");
        assert_eq!(lib.get(pair.id()).unwrap(), p2);
        let p3 = lib.replace_image(pair.id(), Variant::Dark, &new).unwrap();
        assert_eq!(p3.manifest.dark.file, "dark-1.png");
        let leftovers: Vec<_> = fs::read_dir(&p3.dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n == ".manifest.json.tmp" || n.starts_with(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn replace_missing_source_leaves_pair_unchanged() {
        let (td, lib) = open_tmp();
        let pair = pair_in(&td, &lib);
        let missing = td.path().join("missing.jpg");
        assert!(matches!(
            lib.replace_image(pair.id(), Variant::Dark, &missing),
            Err(LibraryError::ImageNotFound(p)) if p == missing
        ));
        assert_eq!(lib.get(pair.id()).unwrap(), pair);
        assert!(pair.dark_path().is_file());
    }

    #[test]
    fn disk_size_is_positive() {
        let (td, lib) = open_tmp();
        let pair = pair_in(&td, &lib);
        assert!(pair.disk_size().unwrap() > 0);
    }

    fn synced() -> (tempfile::TempDir, Library, PathBuf) {
        let td = tempfile::tempdir().unwrap();
        let props = td.path().join("props");
        let lib = Library::open(td.path().join("lib"))
            .unwrap()
            .with_gnome_properties(&props);
        (td, lib, props)
    }

    fn xml_files(dir: &Path) -> Vec<String> {
        let mut v: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn sync_without_folder_is_noop() {
        let (td, lib) = open_tmp();
        pair_in(&td, &lib);
        assert_eq!(lib.sync_gnome_properties().unwrap(), SyncReport::default());
    }

    #[test]
    fn sync_writes_only_shown_pairs_and_is_idempotent() {
        let (td, lib, props) = synced();
        let a = pair_in(&td, &lib);
        let b = pair_in(&td, &lib);
        lib.set_show_in_settings(b.id(), false).unwrap();
        let report = lib.sync_gnome_properties().unwrap();
        assert_eq!(
            report,
            SyncReport {
                written: 1,
                removed: 0
            }
        );
        assert_eq!(xml_files(&props), [gnome_props::file_name(a.id())]);
        let content = fs::read_to_string(props.join(gnome_props::file_name(a.id()))).unwrap();
        assert_eq!(
            content,
            gnome_props::render("x", &a.light_path(), &a.dark_path())
        );
        assert_eq!(lib.sync_gnome_properties().unwrap(), SyncReport::default());
    }

    #[test]
    fn sync_rewrites_on_rename_and_replace() {
        let (td, lib, props) = synced();
        let a = pair_in(&td, &lib);
        lib.sync_gnome_properties().unwrap();
        lib.rename(a.id(), "Renamed & co").unwrap();
        assert_eq!(
            lib.sync_gnome_properties().unwrap(),
            SyncReport {
                written: 1,
                removed: 0
            }
        );
        let file = props.join(gnome_props::file_name(a.id()));
        assert!(
            fs::read_to_string(&file)
                .unwrap()
                .contains("Renamed &amp; co")
        );
        let new = src(td.path(), "new.png");
        let p = lib.replace_image(a.id(), Variant::Light, &new).unwrap();
        assert_eq!(lib.sync_gnome_properties().unwrap().written, 1);
        assert!(fs::read_to_string(&file).unwrap().contains("light-1.png"));
        assert!(p.light_path().is_file());
    }

    #[test]
    fn sync_removes_file_on_toggle_off_and_remove() {
        let (td, lib, props) = synced();
        let a = pair_in(&td, &lib);
        let b = pair_in(&td, &lib);
        lib.sync_gnome_properties().unwrap();
        assert_eq!(xml_files(&props).len(), 2);
        lib.set_show_in_settings(a.id(), false).unwrap();
        assert_eq!(
            lib.sync_gnome_properties().unwrap(),
            SyncReport {
                written: 0,
                removed: 1
            }
        );
        assert_eq!(xml_files(&props), [gnome_props::file_name(b.id())]);
        lib.remove(b.id()).unwrap();
        assert_eq!(
            lib.sync_gnome_properties().unwrap(),
            SyncReport {
                written: 0,
                removed: 1
            }
        );
        assert_eq!(xml_files(&props).len(), 0);
    }

    #[test]
    fn sync_cleans_orphans_and_spares_foreign_files() {
        let (td, lib, props) = synced();
        pair_in(&td, &lib);
        fs::create_dir_all(&props).unwrap();
        fs::write(props.join("duality-x.xml"), "old").unwrap();
        fs::write(props.join("duality-y.xml.tmp"), "old").unwrap();
        fs::write(props.join("other.xml"), "keep1").unwrap();
        fs::write(props.join("duality-notes.txt"), "keep2").unwrap();
        let report = lib.sync_gnome_properties().unwrap();
        assert_eq!(
            report,
            SyncReport {
                written: 1,
                removed: 2
            }
        );
        assert!(!props.join("duality-x.xml").exists());
        assert!(!props.join("duality-y.xml.tmp").exists());
        assert_eq!(
            fs::read_to_string(props.join("other.xml")).unwrap(),
            "keep1"
        );
        assert_eq!(
            fs::read_to_string(props.join("duality-notes.txt")).unwrap(),
            "keep2"
        );
    }

    #[cfg(unix)]
    #[test]
    fn sync_does_not_write_through_tmp_symlink() {
        let (td, lib, props) = synced();
        let a = pair_in(&td, &lib);
        fs::create_dir_all(&props).unwrap();
        let outside = td.path().join("outside.txt");
        fs::write(&outside, "precious").unwrap();
        let name = gnome_props::file_name(a.id());
        std::os::unix::fs::symlink(&outside, props.join(format!("{name}.tmp"))).unwrap();
        lib.sync_gnome_properties().unwrap();
        assert_eq!(fs::read_to_string(&outside).unwrap(), "precious");
        assert!(props.join(&name).is_file());
    }

    #[test]
    fn sync_leaves_directories_alone() {
        let (td, lib, props) = synced();
        pair_in(&td, &lib);
        fs::create_dir_all(props.join("duality-dir.xml")).unwrap();
        fs::write(props.join("duality-orphan.xml"), "old").unwrap();
        lib.sync_gnome_properties().unwrap();
        assert!(props.join("duality-dir.xml").is_dir());
        assert!(!props.join("duality-orphan.xml").exists());
    }

    const SRC_JSON: &str =
        r#""source": { "file": "light-orig.jpg", "crop": { "x": 1, "y": 0, "w": 16, "h": 9 } }"#;

    fn v2_json() -> String {
        EXAMPLE.replace("\"version\": 1", "\"version\": 2").replace(
            "\"original_name\": \"alpine-day.jpg\"",
            &format!("\"original_name\": \"alpine-day.jpg\", {SRC_JSON}"),
        )
    }

    fn invalid(json: &str) -> bool {
        matches!(
            Manifest::from_json(json),
            Err(LibraryError::InvalidManifest(_))
        )
    }

    #[test]
    fn manifest_v1_without_source_loads() {
        let m = Manifest::from_json(EXAMPLE).unwrap();
        assert_eq!(m.version, 1);
        assert_eq!(m.light.source, None);
        assert_eq!(m.required_version(), 1);
        assert!(!m.to_json().contains("source"));
    }

    #[test]
    fn manifest_v2_source_round_trips() {
        let m = Manifest::from_json(&v2_json()).unwrap();
        let s = m.light.source.clone().unwrap();
        assert_eq!(s.file, "light-orig.jpg");
        assert_eq!(
            s.crop,
            CropBox {
                x: 1,
                y: 0,
                w: 16,
                h: 9
            }
        );
        assert_eq!(m.dark.source, None);
        assert_eq!(m.required_version(), 2);
        assert_eq!(Manifest::from_json(&m.to_json()).unwrap(), m);
        let rect: crop::Rect = s.crop.into();
        assert_eq!(CropBox::from(rect), s.crop);
    }

    #[test]
    fn manifest_v1_with_source_is_invalid() {
        let json = v2_json().replace("\"version\": 2", "\"version\": 1");
        assert!(invalid(&json));
    }

    #[test]
    fn manifest_v3_is_unsupported() {
        let json = v2_json().replace("\"version\": 2", "\"version\": 3");
        assert!(matches!(
            Manifest::from_json(&json),
            Err(LibraryError::UnsupportedVersion(3))
        ));
        let json = v2_json().replace("\"version\": 2", "\"version\": 0");
        assert!(matches!(
            Manifest::from_json(&json),
            Err(LibraryError::UnsupportedVersion(0))
        ));
    }

    #[test]
    fn manifest_rejects_bad_source_name_and_box() {
        for bad in ["../x", "a\\\\b", ".h", "", "light.jpg", "dark.jpg"] {
            let json = v2_json().replace("light-orig.jpg", bad);
            assert!(invalid(&json), "{bad}");
        }
        // Equal to the other image's source.
        let both = v2_json().replace(
            "\"original_name\": \"alpine-night.jpg\"",
            &format!("\"original_name\": \"n\", {SRC_JSON}"),
        );
        assert!(invalid(&both));
        for (from, to) in [
            ("\"w\": 16", "\"w\": 0"),
            ("\"h\": 9", "\"h\": 0"),
            ("\"x\": 1", "\"x\": -1"),
            ("\"y\": 0", "\"y\": -1"),
        ] {
            assert!(invalid(&v2_json().replace(from, to)), "{to}");
        }
    }

    fn crop_box() -> CropBox {
        CropBox {
            x: 2,
            y: 0,
            w: 16,
            h: 9,
        }
    }

    fn read_version(pair: &Pair) -> u32 {
        let json = fs::read_to_string(pair.dir.join(MANIFEST_FILE)).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        u32::try_from(v["version"].as_u64().unwrap()).unwrap()
    }

    #[test]
    fn written_version_is_1_without_source_2_with() {
        let (td, lib) = open_tmp();
        let plain = pair_in(&td, &lib);
        assert_eq!(read_version(&plain), 1);
        lib.rename(plain.id(), "y").unwrap();
        assert_eq!(read_version(&plain), 1);

        let img = |path| NewImage {
            path,
            original: None,
        };
        let full = src(td.path(), "full.png");
        let cropped = src(td.path(), "c.png");
        let with = lib
            .add_with_sources(
                "w",
                NewImage {
                    path: &cropped,
                    original: Some((&full, crop_box())),
                },
                img(&src(td.path(), "d.jpg")),
            )
            .unwrap();
        assert_eq!(read_version(&with), 2);
        assert_eq!(lib.rename(with.id(), "z").unwrap().manifest.version, 2);
        assert_eq!(read_version(&with), 2);

        // A manifest that loses its source goes back to 1.
        let mut m = lib.get(with.id()).unwrap().manifest;
        m.light.source = None;
        Library::write_manifest(&with.dir, &mut m).unwrap();
        assert_eq!(m.version, 1);
        assert_eq!(read_version(&with), 1);
    }

    #[test]
    fn add_with_sources_keeps_original_and_crop() {
        let (td, lib) = open_tmp();
        let full = td.path().join("Full.PNG");
        fs::write(&full, b"full").unwrap();
        let cropped = td.path().join("crop.jpg");
        fs::write(&cropped, b"crop").unwrap();
        let dark = src(td.path(), "d.jpg");
        let pair = lib
            .add_with_sources(
                "x",
                NewImage {
                    path: &cropped,
                    original: Some((&full, crop_box())),
                },
                NewImage {
                    path: &dark,
                    original: None,
                },
            )
            .unwrap();
        assert_eq!(pair.manifest.version, 2);
        assert_eq!(pair.manifest.light.file, "light.jpg");
        assert_eq!(pair.manifest.light.original_name, "crop.jpg");
        let source = pair.manifest.light.source.clone().unwrap();
        assert_eq!(source.file, "light-orig.png");
        assert_eq!(source.crop, crop_box());
        assert_eq!(fs::read(pair.light_path()).unwrap(), b"crop");
        assert_eq!(fs::read(pair.dir.join("light-orig.png")).unwrap(), b"full");
        assert_eq!(
            pair.source_path(Variant::Light),
            Some(pair.dir.join("light-orig.png"))
        );
        assert_eq!(
            pair.crop_source_path(Variant::Light),
            pair.dir.join("light-orig.png")
        );
        assert_eq!(pair.crop_box(Variant::Light), Some(crop_box()));
        assert_eq!(pair.manifest.dark.source, None);
        assert_eq!(pair.source_path(Variant::Dark), None);
        assert_eq!(pair.crop_source_path(Variant::Dark), pair.dark_path());
        assert_eq!(pair.crop_box(Variant::Dark), None);
        assert_eq!(lib.get(pair.id()).unwrap(), pair);
        // A dangling original counts as none.
        fs::remove_file(pair.dir.join("light-orig.png")).unwrap();
        assert_eq!(pair.source_path(Variant::Light), None);
        assert_eq!(pair.crop_box(Variant::Light), None);
        assert_eq!(pair.crop_source_path(Variant::Light), pair.light_path());
    }

    #[test]
    fn add_with_sources_without_original_matches_add() {
        let (td, lib) = open_tmp();
        let l = src(td.path(), "a.jpg");
        let d = src(td.path(), "b.png");
        let plain = |path| NewImage {
            path,
            original: None,
        };
        let pair = lib.add_with_sources("x", plain(&l), plain(&d)).unwrap();
        let other = lib.add("x", &l, &d).unwrap();
        assert_eq!(pair.manifest.version, 1);
        assert_eq!(pair.manifest.light, other.manifest.light);
        assert_eq!(pair.manifest.dark, other.manifest.dark);
        assert_eq!(pair.manifest.light.source, None);
        let names = |p: &Pair| {
            let mut v: Vec<_> = fs::read_dir(&p.dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            v.sort();
            v
        };
        assert_eq!(names(&pair), names(&other));
        // A missing original is an error and leaves nothing behind.
        let missing = td.path().join("missing.png");
        let before = fs::read_dir(lib.pairs_dir()).unwrap().count();
        assert!(matches!(
            lib.add_with_sources(
                "x",
                NewImage { path: &l, original: Some((&missing, crop_box())) },
                plain(&d)
            ),
            Err(LibraryError::ImageNotFound(p)) if p == missing
        ));
        assert_eq!(fs::read_dir(lib.pairs_dir()).unwrap().count(), before);
    }

    fn bytes(dir: &Path, name: &str, content: &[u8]) -> PathBuf {
        let p = dir.join(name);
        fs::write(&p, content).unwrap();
        p
    }

    fn dir_names(dir: &Path) -> Vec<String> {
        let mut v: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    fn box2() -> CropBox {
        CropBox {
            x: 0,
            y: 3,
            w: 32,
            h: 18,
        }
    }

    /// A pair whose light image keeps an original: light.jpg ("crop0") + light-orig.png ("full").
    fn sourced_pair(td: &tempfile::TempDir, lib: &Library) -> Pair {
        let full = bytes(td.path(), "full.png", b"full");
        let cropped = bytes(td.path(), "c0.jpg", b"crop0");
        let dark = bytes(td.path(), "d.jpg", b"dark");
        lib.add_with_sources(
            "x",
            NewImage {
                path: &cropped,
                original: Some((&full, crop_box())),
            },
            NewImage {
                path: &dark,
                original: None,
            },
        )
        .unwrap()
    }

    #[test]
    fn replace_with_crop_keep_first_makes_old_file_the_source() {
        let (td, lib) = open_tmp();
        let full = bytes(td.path(), "full.jpg", b"full");
        let dark = bytes(td.path(), "d.jpg", b"dark");
        let pair = lib.add("x", &full, &dark).unwrap();
        assert_eq!(pair.manifest.version, 1);
        let cropped = bytes(td.path(), "cut.PNG", b"crop");
        let p = lib
            .replace_with_crop(
                pair.id(),
                Variant::Light,
                &cropped,
                CropMode::KeepOriginal(crop_box()),
            )
            .unwrap();
        assert_eq!(p.manifest.version, 2);
        assert_eq!(p.manifest.light.file, "light-1.png");
        assert_eq!(p.manifest.light.original_name, "cut.PNG");
        assert_eq!(
            p.manifest.light.source,
            Some(SourceEntry {
                file: "light.jpg".to_owned(),
                crop: crop_box()
            })
        );
        assert_eq!(fs::read(p.light_path()).unwrap(), b"crop");
        assert_eq!(fs::read(p.dir.join("light.jpg")).unwrap(), b"full");
        assert_eq!(p.crop_source_path(Variant::Light), p.dir.join("light.jpg"));
        assert_eq!(p.crop_box(Variant::Light), Some(crop_box()));
        assert_eq!(p.manifest.dark, pair.manifest.dark);
        assert_eq!(lib.get(pair.id()).unwrap(), p);
        assert_eq!(read_version(&p), 2);
    }

    #[test]
    fn replace_with_crop_keep_again_removes_previous_crop_keeps_source() {
        let (td, lib) = open_tmp();
        let pair = sourced_pair(&td, &lib);
        let c1 = bytes(td.path(), "c1.jpg", b"crop1");
        let p1 = lib
            .replace_with_crop(
                pair.id(),
                Variant::Light,
                &c1,
                CropMode::KeepOriginal(box2()),
            )
            .unwrap();
        assert_eq!(p1.manifest.light.file, "light-1.jpg");
        let source = p1.manifest.light.source.clone().unwrap();
        assert_eq!(source.file, "light-orig.png");
        assert_eq!(source.crop, box2());
        assert!(!p1.dir.join("light.jpg").exists());
        assert_eq!(fs::read(p1.dir.join("light-orig.png")).unwrap(), b"full");
        assert_eq!(fs::read(p1.light_path()).unwrap(), b"crop1");
        assert_eq!(
            dir_names(&p1.dir),
            ["dark.jpg", "light-1.jpg", "light-orig.png", "manifest.json"]
        );
        assert_eq!(lib.get(pair.id()).unwrap(), p1);
    }

    #[test]
    fn replace_with_crop_gives_a_new_file_name_each_time() {
        let (td, lib) = open_tmp();
        let pair = pair_in(&td, &lib);
        let c = bytes(td.path(), "c.jpg", b"crop");
        // Each crop gets a name that differs from the current one (GNOME sees a new URI);
        // names freed by earlier crops may be reused, as in `replace_image`.
        let mut previous = pair.manifest.light.file.clone();
        let mut files = Vec::new();
        for mode in [
            CropMode::KeepOriginal(crop_box()),
            CropMode::KeepOriginal(box2()),
            CropMode::DiscardOriginal,
            CropMode::KeepOriginal(crop_box()),
        ] {
            let p = lib
                .replace_with_crop(pair.id(), Variant::Light, &c, mode)
                .unwrap();
            assert_ne!(p.manifest.light.file, previous);
            assert!(p.light_path().is_file());
            previous.clone_from(&p.manifest.light.file);
            files.push(previous.clone());
        }
        assert_eq!(
            files,
            ["light-1.jpg", "light-2.jpg", "light-1.jpg", "light-2.jpg"]
        );
    }

    #[test]
    fn replace_with_crop_discard_removes_source_and_old_file() {
        let (td, lib) = open_tmp();
        let pair = sourced_pair(&td, &lib);
        let c = bytes(td.path(), "c.jpg", b"crop1");
        let p = lib
            .replace_with_crop(pair.id(), Variant::Light, &c, CropMode::DiscardOriginal)
            .unwrap();
        assert_eq!(p.manifest.light.file, "light-1.jpg");
        assert_eq!(p.manifest.light.source, None);
        assert_eq!(p.manifest.version, 1);
        assert_eq!(read_version(&p), 1);
        assert_eq!(
            dir_names(&p.dir),
            ["dark.jpg", "light-1.jpg", "manifest.json"]
        );
        assert_eq!(p.source_path(Variant::Light), None);
        assert_eq!(lib.get(pair.id()).unwrap(), p);
    }

    #[test]
    fn replace_with_crop_discard_without_source_acts_like_replace_image() {
        let (td, lib) = open_tmp();
        let a = pair_in(&td, &lib);
        let b = pair_in(&td, &lib);
        let c = bytes(td.path(), "c.PNG", b"crop");
        let pa = lib
            .replace_with_crop(a.id(), Variant::Dark, &c, CropMode::DiscardOriginal)
            .unwrap();
        let pb = lib.replace_image(b.id(), Variant::Dark, &c).unwrap();
        assert_eq!(pa.manifest.light, pb.manifest.light);
        assert_eq!(pa.manifest.dark, pb.manifest.dark);
        assert_eq!(pa.manifest.version, 1);
        assert_eq!(dir_names(&pa.dir), dir_names(&pb.dir));
    }

    #[test]
    fn replace_with_crop_with_missing_source_drops_the_record() {
        // KeepOriginal: the old stored image becomes the new original.
        let (td, lib) = open_tmp();
        let pair = sourced_pair(&td, &lib);
        fs::remove_file(pair.dir.join("light-orig.png")).unwrap();
        let c = bytes(td.path(), "c.jpg", b"crop1");
        let p = lib
            .replace_with_crop(
                pair.id(),
                Variant::Light,
                &c,
                CropMode::KeepOriginal(box2()),
            )
            .unwrap();
        assert_eq!(
            p.manifest.light.source,
            Some(SourceEntry {
                file: "light.jpg".to_owned(),
                crop: box2()
            })
        );
        assert_eq!(fs::read(p.dir.join("light.jpg")).unwrap(), b"crop0");
        assert_eq!(
            dir_names(&p.dir),
            ["dark.jpg", "light-1.jpg", "light.jpg", "manifest.json"]
        );
        assert_eq!(lib.get(pair.id()).unwrap(), p);

        // DiscardOriginal: the record goes; its name is never removed.
        let pair = sourced_pair(&td, &lib);
        fs::remove_file(pair.dir.join("light-orig.png")).unwrap();
        let p = lib
            .replace_with_crop(pair.id(), Variant::Light, &c, CropMode::DiscardOriginal)
            .unwrap();
        assert_eq!(p.manifest.light.source, None);
        assert_eq!(p.manifest.version, 1);
        assert_eq!(
            dir_names(&p.dir),
            ["dark.jpg", "light-1.jpg", "manifest.json"]
        );
        assert_eq!(lib.get(pair.id()).unwrap(), p);
    }

    #[test]
    fn replace_with_crop_missing_cropped_file_changes_nothing() {
        let (td, lib) = open_tmp();
        let pair = sourced_pair(&td, &lib);
        let before = dir_names(&pair.dir);
        let missing = td.path().join("missing.jpg");
        for mode in [CropMode::KeepOriginal(box2()), CropMode::DiscardOriginal] {
            assert!(matches!(
                lib.replace_with_crop(pair.id(), Variant::Light, &missing, mode),
                Err(LibraryError::ImageNotFound(p)) if p == missing
            ));
        }
        assert_eq!(lib.get(pair.id()).unwrap(), pair);
        assert_eq!(dir_names(&pair.dir), before);
        let c = bytes(td.path(), "c.jpg", b"c");
        assert!(matches!(
            lib.replace_with_crop("nope", Variant::Light, &c, CropMode::DiscardOriginal),
            Err(LibraryError::NotFound(_))
        ));
    }

    #[test]
    fn replace_with_crop_manifest_failure_removes_new_file() {
        let (td, lib) = open_tmp();
        let pair = sourced_pair(&td, &lib);
        // A directory in the way of the manifest's temporary file makes the write fail.
        fs::create_dir(pair.dir.join(".manifest.json.tmp")).unwrap();
        fs::write(pair.dir.join(".manifest.json.tmp").join("x"), "x").unwrap();
        let c = bytes(td.path(), "c.jpg", b"c");
        assert!(
            lib.replace_with_crop(
                pair.id(),
                Variant::Light,
                &c,
                CropMode::KeepOriginal(box2())
            )
            .is_err()
        );
        fs::remove_dir_all(pair.dir.join(".manifest.json.tmp")).unwrap();
        assert_eq!(lib.get(pair.id()).unwrap(), pair);
        assert_eq!(
            dir_names(&pair.dir),
            ["dark.jpg", "light-orig.png", "light.jpg", "manifest.json"]
        );
    }

    #[test]
    fn restore_original_brings_back_source_and_removes_crop() {
        let (td, lib) = open_tmp();
        let pair = sourced_pair(&td, &lib);
        let p = lib.restore_original(pair.id(), Variant::Light).unwrap();
        assert_eq!(p.manifest.light.file, "light-orig.png");
        assert_eq!(p.manifest.light.original_name, "light-orig.png");
        assert_eq!(p.manifest.light.source, None);
        assert_eq!(p.manifest.version, 1);
        assert_eq!(read_version(&p), 1);
        assert_eq!(fs::read(p.light_path()).unwrap(), b"full");
        assert_eq!(
            dir_names(&p.dir),
            ["dark.jpg", "light-orig.png", "manifest.json"]
        );
        assert_eq!(lib.get(pair.id()).unwrap(), p);
        assert!(matches!(
            lib.restore_original("nope", Variant::Light),
            Err(LibraryError::NotFound(_))
        ));
    }

    #[test]
    fn restore_original_without_source_is_a_no_op() {
        let (td, lib) = open_tmp();
        let pair = sourced_pair(&td, &lib);
        let before = dir_names(&pair.dir);
        assert_eq!(
            lib.restore_original(pair.id(), Variant::Dark).unwrap(),
            pair
        );
        assert_eq!(dir_names(&pair.dir), before);
        // A dangling original is no original.
        fs::remove_file(pair.dir.join("light-orig.png")).unwrap();
        assert_eq!(
            lib.restore_original(pair.id(), Variant::Light).unwrap(),
            pair
        );
        assert!(pair.light_path().is_file());
    }

    #[test]
    fn replace_image_drops_the_source_file() {
        let (td, lib) = open_tmp();
        let pair = sourced_pair(&td, &lib);
        let new = bytes(td.path(), "new.png", b"new");
        let p = lib.replace_image(pair.id(), Variant::Light, &new).unwrap();
        assert_eq!(p.manifest.light.file, "light-1.png");
        assert_eq!(p.manifest.light.source, None);
        assert_eq!(p.manifest.version, 1);
        assert_eq!(read_version(&p), 1);
        assert_eq!(
            dir_names(&p.dir),
            ["dark.jpg", "light-1.png", "manifest.json"]
        );
        assert_eq!(lib.get(pair.id()).unwrap(), p);
    }

    #[test]
    fn crop_source_path_falls_back_to_stored_file() {
        let (td, lib) = open_tmp();
        let plain = pair_in(&td, &lib);
        assert_eq!(plain.crop_source_path(Variant::Light), plain.light_path());
        assert_eq!(plain.crop_box(Variant::Light), None);
        let pair = sourced_pair(&td, &lib);
        assert_eq!(
            pair.crop_source_path(Variant::Light),
            pair.dir.join("light-orig.png")
        );
        assert_eq!(pair.crop_source_path(Variant::Dark), pair.dark_path());
        fs::remove_file(pair.dir.join("light-orig.png")).unwrap();
        let pair = lib.get(pair.id()).unwrap();
        assert_eq!(pair.crop_source_path(Variant::Light), pair.light_path());
        assert_eq!(pair.crop_box(Variant::Light), None);
    }

    #[test]
    fn remove_deletes_originals() {
        let (td, lib) = open_tmp();
        let pair = sourced_pair(&td, &lib);
        assert!(pair.dir.join("light-orig.png").is_file());
        lib.remove(pair.id()).unwrap();
        assert!(!pair.dir.exists());
        assert_eq!(dir_names(&lib.pairs_dir()).len(), 0);
    }

    #[test]
    fn no_temp_files_left_after_each_operation() {
        let (td, lib) = open_tmp();
        let no_tmp = |dir: &Path| {
            let left: Vec<_> = dir_names(dir)
                .into_iter()
                .filter(|n| n.starts_with('.'))
                .collect();
            assert!(left.is_empty(), "{left:?}");
        };
        let pair = sourced_pair(&td, &lib);
        no_tmp(&lib.pairs_dir());
        no_tmp(&pair.dir);
        let c = bytes(td.path(), "c.jpg", b"c");
        let missing = td.path().join("missing.jpg");
        let id = pair.id();
        lib.replace_with_crop(id, Variant::Light, &c, CropMode::KeepOriginal(box2()))
            .unwrap();
        no_tmp(&pair.dir);
        lib.replace_with_crop(id, Variant::Dark, &c, CropMode::KeepOriginal(box2()))
            .unwrap();
        no_tmp(&pair.dir);
        let _ = lib.replace_with_crop(id, Variant::Light, &missing, CropMode::DiscardOriginal);
        no_tmp(&pair.dir);
        lib.restore_original(id, Variant::Dark).unwrap();
        no_tmp(&pair.dir);
        lib.replace_with_crop(id, Variant::Light, &c, CropMode::DiscardOriginal)
            .unwrap();
        no_tmp(&pair.dir);
        lib.replace_image(id, Variant::Dark, &c).unwrap();
        no_tmp(&pair.dir);
        lib.remove(id).unwrap();
        no_tmp(&lib.pairs_dir());
    }
}
