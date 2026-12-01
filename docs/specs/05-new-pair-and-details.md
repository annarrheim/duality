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

## Tasks
- [ ] Add rename, replace and set_show_in_settings to core, with tests
- [ ] Build the New Pair dialog with validation
- [ ] Build the mini desktop widget
- [ ] Build the details pane: in-place rename, replace rows and buttons
- [ ] Add the CSS for the cards, chips and mini desktop in `data/resources/style.css`

## Acceptance criteria
- Create a pair with a custom name and "Apply after adding" off, and it's added but not applied
- Rename a pair, restart, and the new name is kept
- Replace the dark image of the applied pair, and switching to dark mode shows the new image immediately
- The window looks reasonable at 360 px wide: the side pane collapses into an overlay using `adw::Breakpoint`

## Decisions
- **Apply after adding** stays in the dialog, on by default.
- **Show in GNOME Settings** is on by default for new pairs.
