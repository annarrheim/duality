# 06 · Drag and drop

## Goal
Images dragged from Files (Nautilus) or another app can be dropped onto the New Pair slots, the details previews or the gallery.

## Depends on
05

## Scope
| Drop target | Payload | Result |
|---|---|---|
| New Pair slot (Light or Dark) | 1 image | Fills that slot |
| New Pair dialog (anywhere else) | 2 images | First fills Light and second fills Dark (the user can swap them) |
| Details preview (Light or Dark) | 1 image | Replaces that image in the pair, after confirming |
| Gallery or empty state | 1 or 2 images | Opens New Pair pre-filled |
| Anything | Not an image, or more than 2 | Rejected with a toast saying why |

- Hover feedback: an accent-colored dashed border and a tint, using the `.drop-target` CSS class (see the mockup)
- A **Swap** button between the slots, in case the order of a 2-image drop was wrong

## Out of scope
- Dragging pairs *out* of Duality (possible later)
- Remote URLs: only local files are accepted. Unsplash comes later.

## Design notes
- Use `gtk::DropTarget` with the types `gdk::FileList` and `gio::File`. Check each file by sniffing its content type with `gio::File::query_info` and `standard::content-type`, accepting only `image/*`.
- Use the `enter`/`leave` signals, or `current-drop`, to toggle the CSS class.
- Collect the parsing and validation in a small `ui::dnd` module, so all the targets share one function: `fn images_from_drop(value) -> Result<Vec<PathBuf>, DropError>`.
- The image-type check goes in core (`core::images::is_supported(path)`) so the CLI can use it too.

## Tasks
- [ ] Add `core::images::is_supported` with tests
- [ ] Add the `ui::dnd` helper and the drop-target CSS
- [ ] Wire the slots, previews, gallery and empty state
- [ ] Add the Swap button to New Pair

## Acceptance criteria
- Dragging one image from Files onto the Dark slot fills it, with the highlight showing while hovering
- Dragging two images onto the gallery opens New Pair with both slots filled
- Dropping a `.txt` file shows a rejection toast and changes nothing
- Dropping onto a details preview asks for confirmation, then replaces the image

## Open questions
None.
