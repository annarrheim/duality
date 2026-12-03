# 02 · Wallpaper setter (simplest feature)

## Goal
In the window, pick a **light** image and a **dark** image and click **Apply**. The desktop wallpaper then changes, and it switches when you toggle dark mode.

## Depends on
01

## Scope
- Two slots ("Light" and "Dark"), each with a `gtk::Picture` preview and a **Choose…** button that opens `gtk::FileDialog` filtered to images
- An **Apply** button (suggested style), enabled only when both slots are filled
- On Apply, `picture-uri` is set to the light file URI and `picture-uri-dark` to the dark one
- A toast "Wallpaper applied"
- Errors (an unreadable file, a failed GSettings write) show as toasts. The app never panics on them.

## Out of scope
- Copying files: this stage uses the original paths, and stage 03 adds copying
- Saving pairs, names or the library

## Design notes
- In core (`src/core/wallpaper.rs`):
  ```rust
  pub trait WallpaperBackend {
      fn apply(&self, light: &Path, dark: &Path) -> Result<()>;
      fn current(&self) -> Result<(Option<PathBuf>, Option<PathBuf>)>;
  }
  pub struct GSettingsBackend;   // gio::Settings::new("org.gnome.desktop.background")
  pub struct MemoryBackend;      // for tests
  ```
  `gio` is not a widget toolkit, so using it in core is allowed.
- Write both keys inside a single `delay()`/`apply()` transaction so the shell sees one change.
- Convert paths to URIs with `gio::File::for_path(p).uri()`, which handles spaces and non-ASCII characters.
- Leave `picture-options` alone. Fit modes are out of scope for v1.
- Accepted formats: whatever GTK's image loaders can open. The file dialog filters by the `image/*` MIME type.

## Interfaces (pinned for implementation)
New dependencies in `Cargo.toml` `[dependencies]`: `gio = "0.22"` (the same version gtk4 0.11 uses) and `thiserror = "2"`. Also add `[dev-dependencies]` `tempfile = "3"`.

`src/lib.rs` gets `pub mod core;`. Inside the crate, refer to it as `crate::core`, because a bare `core::` is ambiguous with the standard `core` crate.

`src/core/mod.rs` (new) contains `pub mod wallpaper;`.

`src/core/wallpaper.rs` (new):
```rust
pub const BACKGROUND_SCHEMA: &str = "org.gnome.desktop.background";

#[derive(Debug, thiserror::Error)]
pub enum WallpaperError {
    #[error("image not found: {0}")]            ImageNotFound(PathBuf),   // !path.is_file()
    #[error("GSettings schema {0} is not installed")] SchemaMissing(&'static str),
    #[error("could not write wallpaper settings: {0}")] Write(String),
}
pub type Result<T, E = WallpaperError> = std::result::Result<T, E>;

/// `file://` URI for a path; percent-encodes spaces and non-ASCII. Uses `gio::File::for_path(p).uri()`.
pub fn path_to_uri(path: &Path) -> String;
/// Inverse; `None` for empty strings and non-`file://` URIs. Uses `gio::File::for_uri(u).path()`.
pub fn uri_to_path(uri: &str) -> Option<PathBuf>;

pub trait WallpaperBackend {
    fn apply(&self, light: &Path, dark: &Path) -> Result<()>;
    fn current(&self) -> Result<(Option<PathBuf>, Option<PathBuf>)>;
}

pub struct GSettingsBackend { settings: gio::Settings }
impl GSettingsBackend {
    /// Looks the schema up with `gio::SettingsSchemaSource::default()` first, because
    /// `gio::Settings::new` aborts when the schema is missing. Returns `SchemaMissing` instead.
    pub fn new() -> Result<Self>;
}

#[derive(Default)]
pub struct MemoryBackend { /* RefCell<(Option<PathBuf>, Option<PathBuf>)>, fail: bool */ }
impl MemoryBackend {
    pub fn new() -> Self;
    /// A backend whose `apply` always returns `Write("simulated failure")`. Used for error-path tests.
    pub fn failing() -> Self;
}
```

**Behaviour of `apply`, for both backends:**
1. If either path is not an existing file, return `ImageNotFound(path)`, checking light first. Nothing is written.
2. `GSettingsBackend`:
   - call `settings.delay()`;
   - `set_string("picture-uri", light_uri)` and `set_string("picture-uri-dark", dark_uri)`;
   - on any error, call `settings.revert()` and return `Write(err.to_string())`;
   - otherwise call `settings.apply()`;
   - never touch `picture-options`.
3. `MemoryBackend` stores both paths, or fails if it was built with `failing()`.

**`current()`:** reads both keys and maps them through `uri_to_path`.

## Design decisions
| Decision | Chosen | Why |
|---|---|---|
| Where the slots live in S02 | They replace the "No wallpaper pairs yet" status page as the window content. S04 moves them into the New Pair dialog and brings the empty state back. | There is no library yet, so the empty state would be misleading |
| Backend lifetime in the UI | Create `GSettingsBackend::new()` on each Apply click, and show an error toast if that fails | Trivial cost. No startup failure mode. |
| Decoding previews | `gio::spawn_blocking` + `gdk::Texture::from_file`, with the texture set on the `gtk::Picture` back on the main thread | `AGENTS.md`: never decode on the main loop |
| Error text | Toast with `"Couldn't open {file name}"` for preview failures, and `err.to_string()` of `WallpaperError` for Apply failures | One source of wording, in core |

## Tasks
<!-- Tier: haiku | sonnet | opus -->
1. [x] **Wallpaper backend in core** — tier: sonnet — files: `Cargo.toml`, `src/lib.rs`, `src/core/mod.rs` (new), `src/core/wallpaper.rs` (new) — uses: Interfaces — done when the unit tests in `wallpaper.rs` pass. They cover:
   - `path_to_uri` with spaces and accents (`/tmp/a b/á.jpg` → `file:///tmp/a%20b/%C3%A1.jpg`), with a round trip through `uri_to_path`;
   - `uri_to_path("")` is `None`, and an `http://` URI is `None`;
   - `MemoryBackend` apply then current;
   - `apply` with a missing light file and with a missing dark file returns `ImageNotFound`;
   - `MemoryBackend::failing()` returns `Write`.

   Tests use `tempfile` for real files and never construct `GSettingsBackend`.
2. [x] **Toast overlay** — tier: haiku — files: `data/resources/ui/window.ui`, `src/ui/window.rs` — done when:
   - an `AdwToastOverlay` with `id="toast_overlay"` wraps the `AdwToolbarView`'s content and is bound as a `#[template_child]`;
   - `DualityWindow` has `pub fn toast(&self, message: &str)`, which adds an `adw::Toast`;
   - build and clippy pass.
3. [x] **Slots and Apply** — tier: sonnet — files: `data/resources/ui/window.ui`, `src/ui/window.rs` (and a new `src/ui/slot.rs` if useful) — uses: Scope, Design notes, Design decisions, Interfaces — done when the window content inside the toast overlay is:
   - two slots side by side, labelled "Light" and "Dark", each with a `gtk::Picture` (about 240×135, `ContentFit::Cover`) and a **Choose…** button;
   - the button opens a `gtk::FileDialog` filtered to the `image/*` MIME type;
   - **Apply** (`suggested-action`) is sensitive only when both slots hold a path;
   - Apply calls `GSettingsBackend::new()?.apply(light, dark)`, then shows "Wallpaper applied", or the error text as a toast;
   - a cancelled dialog changes nothing;
   - build, clippy and tests pass, and the app runs with no GTK warnings.

## Acceptance criteria
- [x] Choose two images, click Apply, and the wallpaper changes
- [x] `gsettings get org.gnome.desktop.background picture-uri-dark` prints the dark image's URI
- [x] Toggling Settings › Appearance › Style between Light and Dark swaps the wallpaper
- [x] A path containing spaces or accents works
- [x] `cargo test` passes and touches no real GSettings

## Open questions
None.

## Changelog
- 2026-12-03: review fixes:
  - `apply` returns `Write` for locked keys, because `delay()` skips the per-key writability check;
  - non-local files and dialog errors show toasts;
  - stale preview decodes are dropped through a pending path per slot, so a failed decode never changes the committed path.
- 2026-12-03: `GSettingsBackend::apply` calls `gio::Settings::sync()` after `apply()`, so short-lived processes (the S08 CLI) don't exit before dconf writes. Accepted: it adds a brief blocking moment on Apply.
- 2026-12-03: found by hand: picking an image made its slot grow. Previews now sit in a fixed 240×135 wrapper (a `GtkScrolledWindow` that doesn't propagate the natural size), and the slot box is homogeneous.
