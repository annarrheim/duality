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

## Tasks
- [ ] Write the types and serde round-trip tests, including a test that a manifest with an unknown future `version` is rejected
- [ ] Implement `Library` with atomic add and with remove
- [ ] Have `applied()` compare the current GSettings URIs with the pair's file paths
- [ ] Switch the GUI's Apply over to the library

## Acceptance criteria
- Apply two images, delete the originals, toggle dark mode, and the wallpaper still works
- `~/.local/share/duality/pairs/<id>/` holds `manifest.json`, `light.*` and `dark.*`
- Unit tests cover add, list, remove, apply and applied, and corrupt-manifest handling, where the bad pair is skipped with a warning and nothing crashes

## Open questions
None.
