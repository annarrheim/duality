# 07 · GNOME Settings integration

## Goal
Pairs with **Show in GNOME Settings** turned on appear in **Settings › Appearance › Background** as light/dark wallpapers, and picking one there works. Turning the switch off or deleting the pair removes it from Settings.

## Depends on
05 (the switch exists), 03 (storage)

## Scope
- For each pair with `show_in_settings = true`, write `~/.local/share/gnome-background-properties/duality-<pair-id>.xml`:
  ```xml
  <?xml version="1.0" encoding="UTF-8"?>
  <!DOCTYPE wallpapers SYSTEM "gnome-wp-list.dtd">
  <wallpapers>
    <wallpaper deleted="false">
      <name>Alpine</name>
      <filename>/home/USER/.local/share/duality/pairs/alpine-3f9c2a/light.jpg</filename>
      <filename-dark>/home/USER/.local/share/duality/pairs/alpine-3f9c2a/dark.jpg</filename-dark>
      <options>zoom</options>
      <shade_type>solid</shade_type>
      <pcolor>#000000</pcolor>
      <scolor>#000000</scolor>
    </wallpaper>
  </wallpapers>
  ```
- Keep the XML in sync on add, rename, replace image, toggle and remove
- `Library::sync_gnome_properties()` rebuilds every `duality-*.xml` from the manifests: it writes missing files, rewrites stale ones and deletes orphans. It runs at app startup.

## Out of scope
- Writing to system folders (`/usr/share/...`)

## Design notes
- `src/core/gnome_props.rs` renders the XML. Escape names properly (`&`, `<`, quotes), using `quick-xml` or careful manual escaping.
- The `duality-` file prefix marks which files Duality owns. Never touch other files in that folder.
- GNOME Settings rereads the folder when its Background page opens. Reopening the page should be enough, with no logout needed. Confirm this on GNOME 51 during implementation.
- Paths in the XML are absolute. If the user's home directory moves, the startup sync fixes them.

## Interfaces (pinned for implementation)
**`core::gnome_props`** (`src/core/gnome_props.rs`, new):
```rust
pub const PREFIX: &str = "duality-";
pub fn file_name(id: &str) -> String;                         // "duality-<id>.xml"
pub fn render(name: &str, light: &Path, dark: &Path) -> String; // exactly the XML in Scope, ending with "\n"
fn escape(text: &str) -> String;                              // & < > " ' → &amp; &lt; &gt; &quot; &apos;
```
- The name and both paths are escaped.
- Paths are written with `to_string_lossy()`.
- Indentation is two spaces, exactly as in Scope.

**`Library`** (`src/core/library.rs`):
```rust
pub struct Library { root: PathBuf, gnome_props: Option<PathBuf> }
pub fn with_gnome_properties(self, dir: impl Into<PathBuf>) -> Self;   // builder; `open` leaves it None
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SyncReport { pub written: usize, pub removed: usize }
pub fn sync_gnome_properties(&self) -> Result<SyncReport>;
```
How `sync_gnome_properties` works:
- **No folder configured:** return `Ok(SyncReport::default())` and touch nothing. Library tests keep using `open` alone.
- Otherwise:
  1. `create_dir_all(dir)`.
  2. **Desired set:** for each pair in `list()` with `show_in_settings`, the file `file_name(id)` with content `render(name, light_path, dark_path)`.
  3. **Write:** for each desired file, if the existing content differs or the file is missing, write `duality-<id>.xml.tmp`, then rename it over the target, and count it in `written`. A file whose content already matches is not rewritten.
  4. **Remove:** for each entry in `dir` whose file name starts with `PREFIX` and ends with `.xml` or `.xml.tmp`, and is not desired, `remove_file` it and count it in `removed`. Entries without the prefix are never opened, written or removed.
  5. Any I/O error becomes `LibraryError::Io` with the path.
- Mutating methods (`add`, `remove`, `rename`, `set_show_in_settings`, `replace_image`) do **not** sync by themselves (see Decisions).

**UI** (`src/ui/`):
- Every `Library::open(glib::user_data_dir().join("duality"))` gets `.with_gnome_properties(glib::user_data_dir().join("gnome-background-properties"))`, in `window.rs` and `new_pair_dialog.rs`.
- `DualityWindow::sync_settings(&self)` runs `sync_gnome_properties()` on the window's library and toasts `"Couldn't update GNOME Settings: {err}"` on error.
- It's called:
  - at startup, after the library opens;
  - after a successful add (the window's `pair-added` handler);
  - after a successful rename, show-in-Settings toggle, replace or delete.

## Tasks
1. [x] **XML renderer and sync**: tier: sonnet. Files: `src/core/gnome_props.rs` (new), `src/core/mod.rs`, `src/core/library.rs`. Uses: Scope (XML), Interfaces (`core::gnome_props`, `Library`). Done when these tests pass (in TempDirs):
   - a snapshot of `render` for "Alpine";
   - escaping of `Rock & Roll <3` and a quote;
   - sync writes files only for pairs with show-in-Settings on;
   - a second sync writes nothing;
   - a rename rewrites the file;
   - toggling off or removing the pair deletes the file;
   - an orphan `duality-x.xml` and a leftover `.xml.tmp` are removed;
   - `other.xml` and `duality-notes.txt` are left untouched, with the same content;
   - with no folder configured, sync is a no-op.
2. [x] **Call sync from the UI**: tier: sonnet. Files: `src/ui/window.rs`, `src/ui/new_pair_dialog.rs`. Uses: Interfaces (UI). Done when sync runs at startup and after every mutation, and build, fmt, clippy and test pass.

## Acceptance criteria
- [x] Turn the switch on, open Settings › Appearance, and the pair is listed with its light/dark thumbnail. Selecting it there changes the wallpaper.
- [x] Turn the switch off, reopen the Settings page, and the pair is gone
- [x] Deleting a pair removes its XML file
- [x] Manually deleting `duality-*.xml` files and restarting Duality brings them back

## Decisions
- **Show in GNOME Settings** is on by default for new pairs. (The CLI opt-out `duality add --no-settings` was dropped with S08, plan D8.)
- **Sync is separate from mutations** (2026-12-04). `Library` mutations don't write the Settings XML. Callers run `sync_gnome_properties()` afterwards: the GUI after each change and at startup, and the CLI after each command (S08). A failed XML write then shows as its own warning, never as a failed add, rename or delete. That repeats S04's lesson, where a pair that was added looked like it had failed. A full sync rewrites only the files that changed, so it stays cheap.
- **The folder is injected** (2026-12-04). `with_gnome_properties(dir)` follows the `Library::open(root)` rule, so core never hard-codes `~/.local/share`. Tests use TempDirs.
- **Manual XML escaping** (2026-12-04). Five entities are enough for text nodes, so no `quick-xml` dependency.

## Changelog
- 2026-12-04: tasks tiered (2 sonnet), interfaces pinned, and the sync design decided.
- 2026-12-04: review fixes:
  - a failed delete still syncs;
  - a failed hide after a successful add counts as added, with a warning toast;
  - sync never writes through a symlinked `.tmp` (it uses `create_new`);
  - folders named `duality-*.xml` are skipped;
  - sync keeps going after an error and returns the first one;
  - characters XML 1.0 forbids are dropped from text.
