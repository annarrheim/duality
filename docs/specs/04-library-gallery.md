# 04 · Library gallery

## Goal
The main window shows all saved pairs in a grid. Each pair can be applied or deleted, and the currently applied one has an **Applied** badge. The library is still there after restarting the app.

## Depends on
03

## Scope
- `PairObject`, a GObject wrapper around `Pair`, kept in a `gio::ListStore`
- A `gtk::GridView` of pair cards:
  - a thumbnail split diagonally between the light and dark images (see `docs/screenshots/library-light.png`)
  - the name below
  - an **Applied** badge, or sun/moon icons
- Selecting a card shows a simple side pane with **Apply** and **Delete**. The full details pane arrives in stage 05.
- Delete asks for confirmation with `adw::AlertDialog`
- The empty state from stage 01 shows when the library is empty
- The temporary stage-02 slot UI moves behind a **New Pair** header button, as a plain dialog for now
- The Applied badge stays correct when the wallpaper is changed outside Duality, by listening to `org.gnome.desktop.background` `changed`

## Out of scope
- Polished New Pair dialog, previews and renaming (stage 05)
- Drag and drop (stage 06)

## Design notes
- Thumbnails: decode at about 400 px wide off the main thread with `gio::spawn_blocking` and `gdk_pixbuf::Pixbuf::from_file_at_scale`, then turn them into a `gdk::Texture`. Cache them in memory, keyed by pair ID.
- Diagonal split: an `gtk::Overlay` holding two `gtk::Picture`s, with the dark one clipped in a custom `snapshot` (`push_clip` with a path), or one `gtk::DrawingArea` that draws both textures.
- Layout: `adw::OverlaySplitView`, with the gallery as content and the pane as sidebar on the right.
- Deleting the applied pair warns: "This pair is your current wallpaper. Deleting it will leave GNOME pointing at missing files." It offers **Cancel** or **Delete Anyway**.

## Tasks
- [ ] Write `PairObject` and load the model from `Library::list()`
- [ ] Build the card widget with the diagonal thumbnail and badge
- [ ] Add selection, the side pane, and Apply and Delete
- [ ] Watch GSettings and refresh the badge when it changes
- [ ] Move the old slot UI into the New Pair dialog

## Acceptance criteria
- Add 3 pairs, restart the app, and all 3 are shown
- Applying pair B moves the badge to B. Changing the wallpaper in GNOME Settings to a stock image removes the badge.
- Deleting a pair removes it from disk and from the grid
- Scrolling stays smooth with 50 pairs, because thumbnails load asynchronously

## Decisions
- The gallery is sorted by date added, newest first.
