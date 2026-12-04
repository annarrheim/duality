# 11 · Polish and README

## Goal
v1.0 is ready: small usability features, robust error handling, and a complete `README.md` with real screenshots.

## Depends on
10

## Scope
**Usability**
- Undo after Apply: the "Wallpaper set to Alpine" toast has an **Undo** button that restores the previous `picture-uri` and `picture-uri-dark` values
- Undo after Delete: the toast "Alpine deleted · Undo". The deletion is soft until the toast times out, and then the files are removed.
- Search: `gtk::SearchBar` with a filter model by name, opened with Ctrl+F or by typing
- Keyboard accelerators:

  | Keys | Action |
  |---|---|
  | Ctrl+N | New Pair |
  | Ctrl+F | Search |
  | Enter | Apply the selected pair |
  | Delete | Delete the selected pair |
  | Ctrl+Q | Quit |

- The window size and the selected pair are remembered with a GSettings schema `io.github.annarrheim.Duality`, installed by the `.deb`

**Robustness**
- A pair with missing or corrupt images shows a warning card ("Images missing") instead of crashing, with a **Remove** action
- Clear messages when the disk is full or the folder isn't writable

**README.md** (final), with these sections:
1. Title, tagline, hero screenshot
2. Features
3. How it works: the GSettings keys, the folder layout, the background-properties XML and the manifest format
4. Requirements: Ubuntu 26.10 or GNOME 51+
5. Installation: `.deb`, and building from source
6. Usage: a GUI walkthrough, plus how to remove user data after `apt remove` (`~/.local/share/duality` and `~/.local/share/gnome-background-properties/duality-*.xml`; moved from S10)
7. Supported image formats
8. Data locations, and how to remove all data
9. Scope: what Duality deliberately doesn't do (no CLI, archives or online sources)
10. Contributing (fmt, clippy, tests, the spec workflow) and License

**Screenshots**: replace the HTML mockups with real captures of the app, and keep the mockup sources for history.

## Out of scope
- New features beyond the spec
- Translations

## Interfaces (pinned for implementation)
**Wallpaper backend** (`src/core/wallpaper.rs`), with two new trait methods for exact undo:
```rust
fn current_uris(&self) -> Result<(String, String)>;            // raw picture-uri, picture-uri-dark
fn set_uris(&self, light: &str, dark: &str) -> Result<()>;     // raw write, no file checks, one delayed transaction + sync()
```
`GSettingsBackend` reads and writes the keys as they are. `MemoryBackend` stores the strings, and its existing path-based `apply` and `current` stay consistent with them.

**Friendly I/O messages** (`LibraryError::Io` Display), chosen by `io::ErrorKind`:
- `StorageFull` gives "Not enough disk space to write {path}";
- `PermissionDenied` and `ReadOnlyFilesystem` give "{path} isn't writable";
- any other kind keeps "{path}: {source}".

**Undo after Apply** (window):
1. Before applying, read `current_uris()`.
2. After a successful apply, show the toast "Wallpaper set to {name}" with the button **Undo**.
3. Undo calls `set_uris(old)` and then `refresh_applied()`. An error shows a toast.

The New Pair "Apply after adding" path is unchanged, with no Undo.

**Undo after Delete** (window). This replaces the confirmation `AlertDialog`, because GNOME's guidelines prefer undo to confirmation:
1. Delete removes the item from the store, clears the selection and shows the toast "{name} deleted" with **Undo**, `timeout` 5 s. The pair's files stay on disk while the toast is up.
2. **Undo:** put the `PairObject` back at its old position and select it.
3. **`dismissed` without Undo:** run `library.remove(id)` and `sync_settings()`, and toast any error.
4. Only one pending delete at a time: starting a new delete first finalizes the previous one.
5. When the window closes (`close-request`), a pending delete is finalized.

**Search:**
- a `gtk::SearchBar` above the gallery, holding a `gtk::SearchEntry`;
- the grid model is a `gtk::FilterListModel` over the store, with a `gtk::StringFilter` on `PairObject`'s `name`, `MatchMode::Substring`, ignoring case;
- the window is the SearchBar's key-capture widget, so typing starts a search;
- the header bar gets a search toggle button.

**Accelerators:**
- `win.new-pair` is Ctrl+N;
- `win.search` is Ctrl+F and toggles the search bar;
- `win.apply` is Enter (KP_Enter too) and applies the selected pair;
- `win.delete` is Delete and deletes the selected pair;
- `app.quit` (Ctrl+Q) already exists.

Enter and Delete are ignored while a text field (the search entry or the rename label) has focus. Disable the actions, or check the focus.

**Window state** (GSettings schema `io.github.annarrheim.Duality`, path `/io/github/annarrheim/Duality/`, file `data/io.github.annarrheim.Duality.gschema.xml`):
- keys: `window-width` i (default 960), `window-height` i (640), `is-maximized` b (false), `selected-pair` s ("");
- the size and maximized state are saved on `close-request` and restored on startup;
- `selected-pair` is saved on every selection change and re-selected after the first `reload`, if the pair still exists;
- schema lookup:
  1. `SettingsSchemaSource::default()`;
  2. in debug builds only, a source made with `from_directory(env!("DUALITY_SCHEMA_DIR"))`, which `build.rs` fills by running `glib-compile-schemas data --targetdir $OUT_DIR`;
  3. if neither has the schema, state isn't remembered, with no panic and no warning toast;
- the `.deb` installs the XML to `usr/share/glib-2.0/schemas/`, and Ubuntu's dpkg trigger compiles it.

**Missing images** (`PairCard`):
- when a card's thumbnail load fails, the card shows a warning state: the `dialog-warning-symbolic` icon, the label "Images missing" and a **Remove** button. Remove runs the Undo-delete flow above for that pair;
- selecting such a pair still opens the pane, where Apply fails with the existing `ImageNotFound` toast.

**Version 1.0.0:**
- `Cargo.toml` version `1.0.0`;
- a metainfo `<release version="1.0.0" date="…">` added above 0.1.0;
- a `debian/changelog` entry `duality (1.0.0)`;
- `git tag -a v1.0.0` after the step is done (orchestrator).

## Tasks
1. [x] **Exact-URI backend and friendly I/O errors**: tier: sonnet. Files: `src/core/wallpaper.rs`, `src/core/library.rs`. Uses: Interfaces (Wallpaper backend, Friendly I/O messages). Done when the new unit tests pass (MemoryBackend round-trip and the three error kinds).
2. [x] **Search and accelerators**: tier: sonnet. Files: `window.ui`, `window.rs`, `src/ui/mod.rs`. Uses: Interfaces (Search, Accelerators). Done when build, clippy and test pass.
3. [x] **Undo for Apply and Delete**: tier: sonnet. Files: `window.rs` (and `window.ui` if needed). Uses: Interfaces (Undo after Apply, Undo after Delete). Done when build, clippy and test pass.
4. [x] **Window state schema**: tier: sonnet. Files: `data/io.github.annarrheim.Duality.gschema.xml` (new), `build.rs`, `src/ui/window.rs`, `Cargo.toml` (the deb asset). Uses: Interfaces (Window state). Done when build, clippy and test pass and `cargo run` restores the size.
5. [x] **Missing-image card**: tier: sonnet. Files: `pair_card.rs`, `pair-card.ui`, `window.rs`. Uses: Interfaces (Missing images). Done when build, clippy and test pass.
6. [x] **README and version 1.0.0**: tier: haiku. Files: `README.md`, `Cargo.toml`, the metainfo, `debian/changelog`. Uses: Scope (README sections), Interfaces (Version 1.0.0). Done when every README claim matches the code (no CLI, no import/export).
7. [x] **Real screenshots** (user): capture `docs/screenshots/library-light.png` and `new-pair-dark.png` (saved as `new-pair-add.png`, see Changelog) from the running app, replacing the mockup PNGs. The HTML mockup sources stay in `docs/screenshots/src/`.
8. [ ] **Tag `v1.0.0`** (orchestrator), after the step is done.

## Acceptance criteria
- [x] Apply, then Undo, restores the exact previous wallpaper (including a stock GNOME one)
- [x] Delete, then Undo, keeps the pair. Without Undo, the files are gone about 5 seconds later.
- [x] Typing "dun" in the gallery filters to Dunes
- [x] Every claim in the README can be checked against the running app
- [ ] A fresh Ubuntu 26.10 VM can install the `.deb` from the README instructions alone (not verified, see Deferred)

## Deferred
- **Fresh-VM install check** (2026-12-04): installing from the README alone on a fresh Ubuntu 26.10 VM wasn't run. The `.deb` install was checked by hand on the development machine in S10. Run it before publishing a release.

## Decisions
- **Undo replaces the delete confirmation** (2026-12-04), following GNOME's guidelines (undo over confirmation). A pending delete is finalized when the toast is dismissed, when another delete starts, or when the window closes.
- **Raw URIs for undo** (2026-12-04). Undo restores the exact previous `picture-uri` and `picture-uri-dark` strings. Converting through paths would lose non-`file://` values and the formatting of stock GNOME wallpapers.
- **The schema also works from source** (2026-12-04). Debug builds load a schema that `build.rs` compiles into `OUT_DIR`. Without any schema, window state isn't remembered, and nothing fails.
- **Ctrl+O dropped** with import (plan D8).
- **The user takes the screenshots** (2026-12-04). Wayland doesn't allow unattended window captures.
- **The mockup sources are deleted** (2026-12-04, user decision). With real screenshots, `docs/screenshots/src/` (the HTML mockups and `render.sh`) has no further use. Git history keeps it.

## Changelog
- 2026-12-04: the README drops the CLI examples and the Unsplash roadmap after the scope cut (plan D8).
- 2026-12-04: tasks tiered (5 sonnet, 1 haiku, plus a user task and the tag), interfaces pinned, and Ctrl+O dropped.
- 2026-12-04, review fixes:
  - Ctrl+Q closes the windows before quitting, so a pending delete is finalized and the window state saved;
  - `delete_pair_object` compares the selected item, not a filtered position;
  - Enter and Delete work only while the gallery has focus (GridView `activate`, plus a local shortcut for Delete), so they never act behind a dialog. As a side effect, double-clicking a card applies it, with Undo;
  - the release build is warning-free.
- 2026-12-04: found by hand, the gallery card kept its old thumbnail after Replace. GTK reuses the row widget on `items_changed` for the same item, so the card was never rebound. `PairObject` now emits `pair-changed` from `set_pair`, and `PairCard` reloads its thumbnail on that signal. The `items_changed` workaround is removed.
- 2026-12-04: the dark New Pair screenshot is saved as `docs/screenshots/new-pair-add.png`. The README, the metainfo screenshot URL and `AGENTS.md` point to it.
