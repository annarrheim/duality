# 05 · New Pair dialog and details pane

## Goal
The UI matches the mockups: a proper **New Pair** dialog and a **details pane** with side-by-side desktop previews, renaming and image replacement.

## Depends on
04

## Scope
**New Pair dialog** (`adw::Dialog`, see `docs/screenshots/new-pair-dark.png`):
- The header bar has **Cancel** and **Add to Library**. The second is enabled once both images are set and the name isn't empty.
- A name entry (`adw::EntryRow`), pre-filled from the first image's file name
- Light and Dark slots: an empty slot shows a placeholder and **Choose…**, a filled one shows the image, a chip with the file name and resolution, and **Change…**
- Switches: **Show in GNOME Settings** (stored now, used in stage 07) and **Apply after adding** (default on)
- A hint explaining that images are copied to `~/.local/share/duality/pairs`

**Details pane** (see `docs/screenshots/library-light.png`):
- The pair name as a title, editable in place (pencil button or double-click), plus its date, image count and size on disk
- Two "mini desktop" previews: the image with a fake top bar, dock and window, labelled with the original file names
- Rows:
  - the Show in GNOME Settings switch
  - Replace light image…
  - Replace dark image…
- Buttons: **Apply** (shows ✓ Applied when it's the current pair), **Export** (disabled until stage 09) and **Delete**

## Out of scope
- Drag and drop onto slots and previews (stage 06)
- Any image editing

## Design notes
- Core additions: `Library::rename(id, name)`, `Library::replace_image(id, Variant::Light|Dark, src)` (atomic, removes the old file) and `Library::set_show_in_settings(id, bool)`.
- When the applied pair's image is replaced, apply it again so GNOME picks up the new file. GNOME caches by URI, so the new file needs a different name (e.g. `light-<n>.jpg`), or the URI has to be rewritten.
- The mini desktop is a custom widget: an `gtk::Overlay` holding a `gtk::Picture` (`ContentFit::Cover`) plus some decorative boxes styled with CSS. It is reused in stage 06 as a drop target.
- Image metadata (dimensions) comes from `gdk_pixbuf::Pixbuf::file_info`.

## Interfaces (pinned for implementation)
**Core (`src/core/library.rs`):**
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant { Light, Dark }            // as_str(): "light" / "dark"

// new LibraryError variant
#[error("the name can't be empty")] EmptyName,

impl Pair {
    /// Sum of the sizes of the regular files in `dir`.
    pub fn disk_size(&self) -> std::io::Result<u64>;
}
impl Library {
    /// Trimmed name. An empty name gives `EmptyName`. The id and folder never change.
    pub fn rename(&self, id: &str, name: &str) -> Result<Pair>;
    pub fn set_show_in_settings(&self, id: &str, show: bool) -> Result<Pair>;
    /// Copies `src` into the pair under a NEW file name `<variant>-<n>.<ext>`, so GNOME sees a new URI.
    /// `n` is the smallest integer ≥ 1 that is not taken. The extension is lowercased, or omitted
    /// when there is none. The old file is removed after the manifest is updated.
    pub fn replace_image(&self, id: &str, variant: Variant, src: &Path) -> Result<Pair>;
}
```
**Manifest writes are atomic:** write `<dir>/.manifest.json.tmp`, then rename it over `manifest.json`. All three new methods use one private helper. `add` keeps its signature and still sets `show_in_settings: true`.

**`replace_image` order:**
1. `get(id)` (gives `NotFound`), then check `src.is_file()` (gives `ImageNotFound`).
2. Copy to `<dir>/.tmp-<newname>`, then rename it to `<dir>/<newname>`.
3. Update the manifest entry: `file` is the new name, and `original_name` is the source file name.
4. Write the manifest atomically.
5. Remove the old file as best effort.

On an error, clean up anything already written for the new file as best effort. A crash can leave at most one unreferenced image file.

**UI:**
- **`PairObject`:**
  - store the pair in a `RefCell<Pair>`, so it can change;
  - `set_pair(&self, pair: Pair)` replaces the pair and sets and notifies `name`;
  - `PairCard` binds its name label to the `name` property, so renames show in the grid.
- **`NewPairDialog`** (`new-pair-dialog.ui`, `new_pair_dialog.rs`), following `docs/screenshots/new-pair-dark.png`:
  - header bar with no title buttons, **Cancel** at the start and **Add to Library** (`suggested-action`) at the end;
  - an `AdwPreferencesGroup` with an `AdwEntryRow` titled "Name";
  - the two slots, keeping the fixed 240×135 previews. An empty slot shows a placeholder icon (`image-x-generic-symbolic`) and the label "Light" or "Dark". A filled slot shows the picture and a chip label (`.chip`) reading `"{file name} · {w}×{h}"`. The button label is "Choose…" when empty and "Change…" when filled;
  - an `AdwPreferencesGroup` with two `AdwSwitchRow`s, "Show in GNOME Settings" (on) and "Apply after adding" (on);
  - a hint label (`dim-label`, `caption`, wrapping): "Images are copied to ~/.local/share/duality/pairs, so you can move or delete the originals."
- **`MiniDesktop`** (`src/ui/mini_desktop.rs`, `data/resources/ui/mini-desktop.ui`):
  - a fixed-size widget, 176×110 by default, made with the same non-propagating wrapper trick as the slots;
  - a `gtk::Overlay` holding a `gtk::Picture` (cover, can-shrink) and decorative boxes with the CSS classes `.mini-topbar` (a thin full-width bar on top), `.mini-dock` (a small rounded bar at bottom centre) and `.mini-window` (a rounded rectangle at about 45%×45%, offset from the top-left);
  - it has rounded corners and clips its content;
  - API: `set_texture(&self, texture: Option<&gdk::Texture>)`.
- **Details pane** (the window sidebar, `window.ui`/`window.rs`), following `docs/screenshots/library-light.png`:
  1. a `gtk::EditableLabel` for the name (CSS `title-2`) plus a pencil button (`document-edit-symbolic`) that calls `start_editing()`;
  2. a subtitle (`dim-label`): `"Added {date} · 2 images · {size}"`. The date is `glib::DateTime::from_unix_local(created).format("%e %b %Y")`, trimmed, and the size is `glib::format_size(disk_size)`;
  3. two `MiniDesktop`s side by side, each with a caption below: `"Light · {original_name}"` and `"Dark · {original_name}"`. Their textures come from the `ThumbnailCache`;
  4. an `AdwPreferencesGroup` with an `AdwSwitchRow` "Show in GNOME Settings", plus two activatable `AdwActionRow`s, "Replace light image…" and "Replace dark image…", each with a `document-open-symbolic` suffix;
  5. buttons: **Apply** (`suggested-action`, `pill`), which reads "Applied" with `object-select-symbolic` and is insensitive while the pair is applied; **Export** (insensitive, tooltip "Coming soon"); **Delete** (`destructive-action`).
- **Breakpoint:** dropped on 2026-12-03 (see Decisions). The window's minimum size is 720×500 instead.

## Design decisions
| Decision | Chosen | Rejected | Why |
|---|---|---|---|
| Showing "Applied" | The Apply button changes to "Applied" and is insensitive | A separate badge in the pane | The mockup shows a ✓ Applied state on the button |
| Re-apply after replace | If the pair was applied before the replace, call `library.apply(id, backend)` after it | Rewriting GSettings URIs by hand | The new file name gives a new URI, so a normal apply works |
| Name pre-fill in New Pair | Fill the name from the first chosen image's stem until the user types in the name field | Always overwrite | Never clobber the user's text |
| Show in Settings on add | `add(...)`, then `set_show_in_settings(id, false)` only when the switch is off | Changing `add`'s signature | Keeps the S03 API stable. The second write is cheap. |
| Toasts after New Pair | "Wallpaper applied" when "Apply after adding" is on and it succeeds. Otherwise `"{name}" added`. Errors become toasts. The dialog emits `pair-added` and closes once the add succeeds. | — | Same flow as the S04 fix |
| Thumbnail refresh after replace | `cache.remove(id)`, update the `PairObject` with `set_pair`, then reload the card and pane textures | — | The images changed |
| Rename commit | When `EditableLabel` stops editing: if the trimmed text changed and isn't empty, call `rename`, then `set_pair`; otherwise revert the text. Errors become toasts plus a revert. | — | — |

## Tasks
<!-- Tier: haiku | sonnet | opus -->
1. [x] **Core: rename, show-in-settings, replace, disk size** — tier: sonnet — files: `src/core/library.rs` — uses: Interfaces (Core) — done when the new API exists and these tests pass on a `TempDir`:
   - rename persists after reopening the library;
   - an empty name gives `EmptyName`;
   - `set_show_in_settings(false)` persists;
   - replace gives `light-1.jpg`, a second replace gives `light-2.jpg` (or the smallest free number), the old file is gone, and the manifest points to the new file;
   - replace with a missing source gives `ImageNotFound`, and the pair is unchanged;
   - `disk_size` is greater than 0;
   - no `.manifest.json.tmp` or `.tmp-*` files are left in the pair folder.
2. [x] **Mutable PairObject and live card name** — tier: haiku — files: `src/ui/pair_object.rs`, `src/ui/pair_card.rs` — uses: Interfaces (PairObject) — done when `set_pair` exists, the card binds its name label to `name` (and releases the binding in unbind), and build and clippy pass.
3. [x] **Mini desktop widget** — tier: sonnet — files: `src/ui/mini_desktop.rs` (new), `data/resources/ui/mini-desktop.ui` (new), `data/resources/resources.gresource.xml`, `data/resources/style.css`, `src/ui/mod.rs` — uses: Interfaces (MiniDesktop) — done when the widget and its CSS exist and are registered, build and clippy pass, and there are no GTK or CSS warnings.
4. [x] **New Pair dialog per mockup** — tier: sonnet — files: `src/ui/new_pair_dialog.rs`, `data/resources/ui/new-pair-dialog.ui`, `data/resources/style.css` (the `.chip` class only) — uses: Interfaces (NewPairDialog), Design decisions (Name pre-fill, Show in Settings on add, Toasts after New Pair) — done when:
   - Add to Library is enabled only when both slots are filled and the trimmed name isn't empty;
   - the switches are honoured;
   - the chip shows the name and resolution (from `gdk_pixbuf::Pixbuf::file_info` in the decode worker);
   - build and clippy pass, with no warnings.
5. [x] **Details pane layout** — tier: sonnet — files: `window.ui`, `window.rs` — uses: Interfaces (Details pane, items 1–5 layout only), Design decisions (Showing "Applied") — done when the pane shows the name, subtitle, two mini desktops with captions, the rows and the buttons for the selected pair, Apply/Applied follows `applied`, Export is insensitive, the existing Apply and Delete still work, and build and clippy pass.
6. [x] **Details pane actions** — tier: sonnet — files: `window.rs` (and `window.ui` if needed) — uses: Interfaces (Details pane), Design decisions (Rename commit, Re-apply after replace, Thumbnail refresh after replace) — done when the pencil and double-click rename work, the Show in GNOME Settings switch persists, the replace rows replace through a file dialog (copy in `spawn_blocking`, re-apply if the pair was applied), and build and clippy pass.
7. [x] **Narrow-window breakpoint** — tier: haiku — files: `window.ui`, `window.rs` — uses: Interfaces (Breakpoint) — done when at ≤ 600sp the split view collapses into an overlay, closing it clears the selection, and there are no GTK warnings.

## Acceptance criteria
- [x] Create a pair with a custom name and "Apply after adding" off, and it's added but not applied
- [x] Rename a pair, restart, and the new name is kept
- [x] Replace the dark image of the applied pair, and switching to dark mode shows the new image immediately
- [x] The window has a minimum size of 720×500, at which the gallery and the side pane both fit side by side, with no overlay (changed 2026-12-03, see Decisions)

## Decisions
- **Minimum window size instead of an overlay** (2026-12-03, user decision). Found by hand: at narrow widths the overlaid pane hid the pairs. The window now has a minimum size of 720×500, and the 600sp breakpoint and its collapse handling were removed. This replaces the original 360 px acceptance criterion.
- **Apply after adding** stays in the dialog, on by default.
- **Show in GNOME Settings** is on by default for new pairs.

## Changelog
- 2026-12-03: pre-fill follows the spec: only the first committed image fills an empty, untouched name. The first implementation refilled the name on every image.
- 2026-12-03: review fixes:
  - resizing across the breakpoint no longer changes the selection, because collapse-driven show-sidebar changes are ignored;
  - `replace_image` removes a partial `.tmp-*` when the copy fails;
  - Add to Library stays insensitive while an add runs;
  - texture loads apply only if the pair's image files are unchanged, which avoids stale thumbnails after a replace;
  - a pending rename is committed to the pair being edited before the pane switches pairs.
- 2026-12-03: found by hand:
  - the Apply button showed a missing-image icon, because `AdwButtonContent` was given an empty icon name. It's now a `GtkImage` that is visible only when applied, plus a label;
  - the pane covered the pairs on narrow windows. Replaced the breakpoint with a 720×500 minimum window size.
