# 03 · Pair storage

## Goal
Applying a light/dark selection saves it as a **pair**: both images are copied into Duality's data folder and the wallpaper points at the copies. Deleting or moving the original files no longer breaks the wallpaper.

## Depends on
02

## Scope
- The core types `Pair`, `Manifest` and `Library` in `src/core/library.rs`
- Folder layout:
  ```
  ~/.local/share/duality/
    pairs/<pair-id>/
      manifest.json
      light.<ext>
      dark.<ext>
  ```
- `manifest.json` (versioned):
  ```json
  {
    "version": 1,
    "id": "alpine-3f9c2a",
    "name": "Alpine",
    "created": "2026-11-28T10:24:00Z",
    "light": { "file": "light.jpg", "original_name": "alpine-day.jpg" },
    "dark":  { "file": "dark.jpg",  "original_name": "alpine-night.jpg" },
    "show_in_settings": true
  }
  ```
- The `Library` API:
  - `open(root)`
  - `list()`
  - `get(id)`
  - `add(name, light_src, dark_src) -> Pair`
  - `remove(id)`
  - `apply(id, &dyn WallpaperBackend)`
  - `applied(&dyn WallpaperBackend) -> Option<id>`
- The GUI from stage 02 now calls `library.add(...)` and then `library.apply(...)`. The pair is named after the light file's stem; real naming arrives in stage 05.

## Out of scope
- Showing the library in the UI (stage 04)
- Settings integration (stage 07). The `show_in_settings` field exists but isn't used yet.

## Design notes
- The root comes from `glib::user_data_dir()/duality`. `Library::open` takes the root as a parameter so tests can use a `tempfile::TempDir`.
- ID: a slug of the name plus 6 random hex characters. It is unique within the library and never reused.
- Writes are atomic: copy into `pairs/.tmp-<id>/`, write the manifest, then `rename` the folder into place. A crash never leaves a half-written pair.
- Keep the original file extension, lowercased.
- Removing the pair that is currently applied is allowed. The wallpaper keys are left as they are, and the UI shows a warning (stage 04).
- Dependencies: `serde`, `serde_json`, `thiserror`, `chrono` or `jiff`, `rand`, plus `tempfile` for development.

## Interfaces (pinned for implementation)
**New dependencies:**
- `serde = { version = "1", features = ["derive"] }`
- `serde_json = "1"`
- `jiff = { version = "1", features = ["serde"] }`

The random hex comes from `glib::random_int()`, which is already available through `gio::glib`, so `rand` isn't needed.

`src/core/mod.rs` gets `pub mod library;`.

`src/core/library.rs` (new):
```rust
pub const MANIFEST_VERSION: u32 = 1;
pub const MANIFEST_FILE: &str = "manifest.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageEntry { pub file: String, pub original_name: String }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub created: jiff::Timestamp,          // serialized as RFC 3339, e.g. "2026-11-28T10:24:00Z"
    pub light: ImageEntry,
    pub dark: ImageEntry,
    pub show_in_settings: bool,
}
impl Manifest {
    /// Parses JSON. Rejects `version` != MANIFEST_VERSION with `UnsupportedVersion`.
    pub fn from_json(json: &str) -> Result<Self>;
    pub fn to_json(&self) -> String;       // pretty-printed
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair { pub manifest: Manifest, pub dir: PathBuf }
impl Pair {
    pub fn id(&self) -> &str;
    pub fn name(&self) -> &str;
    pub fn light_path(&self) -> PathBuf;   // dir.join(manifest.light.file)
    pub fn dark_path(&self) -> PathBuf;
}

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error("{path}: {source}")]                Io { path: PathBuf, #[source] source: std::io::Error },
    #[error("invalid manifest: {0}")]            InvalidManifest(String),
    #[error("unsupported manifest version {0}")] UnsupportedVersion(u32),
    #[error("no pair with id {0}")]              NotFound(String),
    #[error("image not found: {0}")]             ImageNotFound(PathBuf),
    #[error(transparent)]                        Wallpaper(#[from] WallpaperError),
}
pub type Result<T, E = LibraryError> = std::result::Result<T, E>;

/// "Fotos de verano!" -> "fotos-de-verano". Rules: ASCII alphanumerics are lowercased, and every
/// other run of characters becomes one '-'. Leading and trailing '-' are trimmed, and the result
/// is cut to 32 chars (then trimmed of '-' again). An empty result becomes "pair".
pub fn slugify(name: &str) -> String;

pub struct Library { root: PathBuf }
impl Library {
    /// Creates `root/pairs` if missing. Removes leftover `pairs/.tmp-*` folders from crashed writes.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self>;
    pub fn root(&self) -> &Path;
    pub fn pairs_dir(&self) -> PathBuf;                 // root/pairs
    /// All valid pairs, newest first (by `created`). Skips hidden entries (names starting with '.')
    /// and non-directories. A pair whose manifest is missing, unreadable, invalid or of another
    /// version is skipped with `glib::g_warning!("duality", ...)`. It never fails because of one bad pair.
    pub fn list(&self) -> Result<Vec<Pair>>;
    /// `NotFound` for unknown ids and for ids that aren't a plain folder name
    /// (empty, '.', '..', or containing '/' or '\\').
    pub fn get(&self, id: &str) -> Result<Pair>;
    pub fn add(&self, name: &str, light_src: &Path, dark_src: &Path) -> Result<Pair>;
    pub fn remove(&self, id: &str) -> Result<()>;
    pub fn apply(&self, id: &str, backend: &dyn WallpaperBackend) -> Result<()>;
    /// The id of the pair whose light AND dark paths equal `backend.current()`, if any.
    pub fn applied(&self, backend: &dyn WallpaperBackend) -> Result<Option<String>>;
}
```

## Key logic
**`add(name, light_src, dark_src)`:**
1. Check that `light_src` and then `dark_src` are files. If not, return `ImageNotFound(path)`.
2. Pick the ID: loop, setting `id = format!("{}-{:06x}", slugify(name), glib::random_int() & 0xFF_FFFF)`, until `pairs/<id>` doesn't exist.
3. Create the temporary folder `tmp = pairs/.tmp-<id>`.
4. Copy the images:
   - `ext(src)` is the source extension, lowercased. With no extension the file name is just `light` or `dark`.
   - copy `light_src` to `tmp/light.<ext>` and `dark_src` to `tmp/dark.<ext>`;
   - `original_name` is the source file name (lossy UTF-8).
5. Write `tmp/manifest.json` with:
   - `version` 1;
   - `name`: the trimmed name, or the light file's stem if the trimmed name is empty;
   - `created`: `Timestamp::now()`;
   - `show_in_settings`: `true`.
6. Rename `tmp` to `pairs/<id>`.
7. On any error after step 3, `remove_dir_all(tmp)` as best effort, then return the error as `Io { path, source }`.

**`remove(id)`:**
1. Resolve the pair with `get(id)`.
2. Rename its folder to `pairs/.tmp-rm-<id>`.
3. Call `remove_dir_all` on it.

The folder disappears from `list()` atomically. Anything left after a crash is cleaned up by `open`.

## Design decisions
| Decision | Chosen | Rejected | Why |
|---|---|---|---|
| Random source | `glib::random_int()` | the `rand` crate | Already a dependency, and 24 bits is plenty when combined with the slug |
| Timestamp type | `jiff::Timestamp` | chrono, a hand-formatted `SystemTime` | Serde support and RFC 3339 out of the box |
| Corrupt pairs | Skipped in `list()` with a GLib warning | Failing the whole list | Matches the acceptance criteria. One bad folder must not hide the others. |
| Versions | Only `version == 1` is accepted | Accepting newer versions | A future format may change semantics. Reject instead of guessing. |
| GUI wiring | On Apply: `Library::open(glib::user_data_dir().join("duality"))`, then `add(light stem, light, dark)`, then `apply(id, &GSettingsBackend::new()?)`, then the toast "Wallpaper applied". Errors become toasts with the error text. | Holding a `Library` in the window | Simplest for now. S04 introduces the long-lived library model. |
| Name of a GUI-added pair | The light file's stem | — | Given by the spec. S05 brings real naming. |

## Tasks
<!-- Tier: haiku | sonnet | opus -->
1. [x] **Types and manifest** — tier: sonnet — files: `Cargo.toml`, `src/core/mod.rs`, `src/core/library.rs` (new) — uses: Interfaces — done when all of the following are in place:
   - `ImageEntry`, `Manifest`, `Pair`, `LibraryError`, `Result` and `slugify` exist, and `Library` has a stub only for what is needed to compile;
   - a serde round-trip test passes, using the example manifest from Scope verbatim;
   - a `version: 2` manifest gives `UnsupportedVersion(2)`;
   - invalid JSON gives `InvalidManifest`;
   - `slugify` cases pass: "Alpine" → "alpine", "Fotos de verano!" → "fotos-de-verano", "  " → "pair", "Ñandú" → "and", and a 50-char name is cut to ≤ 32 with no trailing '-'.
2. [x] **Library storage** — tier: sonnet — files: `src/core/library.rs` — uses: Interfaces, Key logic, Design decisions — done when `open`, `list`, `get`, `add` and `remove` are implemented and these unit tests pass on a `TempDir`:
   - add creates `pairs/<id>/{manifest.json, light.jpg, dark.png}` with lowercased extensions (sources `a.JPG`, `b.png`);
   - list is newest first: write two manifests with different `created` values;
   - a corrupt manifest folder and a `version: 2` folder are skipped while a valid pair is still listed;
   - `get` of an unknown ID and of "../x" gives `NotFound`;
   - remove deletes the folder;
   - add with a missing source gives `ImageNotFound` and leaves no `.tmp-*` folder;
   - `open` removes a planted `.tmp-abc` folder.
3. [x] **Apply and applied** — tier: haiku — files: `src/core/library.rs` — uses: Interfaces — done when `apply` and `applied` are implemented and these tests pass with `MemoryBackend`:
   - after `apply(id)`, `applied()` is `Some(id)`;
   - an empty backend gives `None`;
   - after the pair is removed, `applied()` is `None`;
   - `apply` of an unknown ID gives `NotFound`.
4. [x] **GUI Apply through the library** — tier: sonnet — files: `src/ui/window.rs` — uses: Design decisions (GUI wiring) — done when Apply copies through the library as described, build, clippy and tests pass, and `timeout 4 cargo run` shows no GTK warnings.

## Acceptance criteria
- [x] Apply two images, delete the originals, toggle dark mode, and the wallpaper still works
- [x] `~/.local/share/duality/pairs/<id>/` holds `manifest.json`, `light.*` and `dark.*`
- [x] Unit tests cover add, list, remove, apply and applied, and corrupt-manifest handling, where the bad pair is skipped with a warning and nothing crashes

## Open questions
None.

## Changelog
- 2026-12-03: review fixes in `library.rs`:
  - a pair is invalid when its manifest `id` doesn't match its folder name;
  - manifest image `file` values must be plain file names;
  - `get` rejects ids starting with '.';
  - an id counts as free only if neither `pairs/<id>` nor `pairs/.tmp-<id>` exists, and a failed add only deletes a folder it created;
  - `remove` first clears a stale `.tmp-rm-<id>`;
  - an empty extension counts as none.

  Accepted:
  - on Apply, reopening the library does small reads on the main thread (no image I/O);
  - a pair added before a failed apply stays in the library.
