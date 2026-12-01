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

## Tasks
- [ ] Add `WallpaperBackend`, `GSettingsBackend` and `MemoryBackend`, with unit tests for the URI conversion and the error paths
- [ ] Build the slots, file dialogs and Apply button in the window
- [ ] Add an `adw::ToastOverlay` to the window for feedback

## Acceptance criteria
- Choose two images, click Apply, and the wallpaper changes
- `gsettings get org.gnome.desktop.background picture-uri-dark` prints the dark image's URI
- Toggling Settings › Appearance › Style between Light and Dark swaps the wallpaper
- A path containing spaces or accents works
- `cargo test` passes and touches no real GSettings

## Open questions
None.
