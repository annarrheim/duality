# 06 · Drag and drop

## Goal
Images dragged from Files (Nautilus) or another app can be dropped onto the Light and Dark slots of the New Pair dialog.

## Depends on
05

## Scope
| Drop target | Payload | Result |
|---|---|---|
| New Pair slot (Light or Dark) | 1 image | Fills that slot, exactly as if it had been chosen with **Choose…** (same preview, chip and name pre-fill) |
| New Pair slot | Not an image, more than 1 file, or not a local file | Rejected with a toast saying why. The slot is unchanged. |

- Hover feedback: an accent-colored dashed border and a tint on the slot, using the `.drop-target` CSS class (see the mockup `docs/screenshots/new-pair-dark.png`)

## Out of scope
- Dropping anywhere else: the rest of the New Pair dialog, the details pane previews, the gallery and the empty state (dropped from scope on 2026-12-03, see Decisions)
- Multi-image drops and the **Swap** button, which only existed for 2-image drops
- Dragging pairs *out* of Duality (possible later)
- Remote URLs: only local files are accepted. Unsplash comes later.

## Design notes
- Use one `gtk::DropTarget` per slot with the types `gdk::FileList` and `gio::File`. Check the file by sniffing its content type with `gio::File::query_info` and `standard::content-type`, through `core::images`.
- Use the `enter`/`leave` signals, or `current-drop`, to toggle the CSS class.
- Keep the parsing and validation in a small `ui::dnd` module: `fn image_from_drop(value) -> Result<PathBuf, DropError>`.
- The image-type check goes in core (`core::images::is_supported(path)`), so the CLI can use it too. It follows the format rules decided in S13.
- After validation, the drop reuses the slot's existing intake path: the same function the file dialog result goes through.

## Tasks
- [ ] Add `core::images::is_supported` with tests
- [ ] Add the `ui::dnd` helper and the drop-target CSS
- [ ] Wire both New Pair slots

## Acceptance criteria
- Dragging one image from Files onto the Dark slot fills it, with the highlight showing while hovering
- Dropping an image onto the empty Light slot pre-fills the name, as **Choose…** does
- Dropping a `.txt` file or two images onto a slot shows a rejection toast and changes nothing
- Formats outside S13's list are rejected with a clear message

## Open questions
None.

## Decisions
- **Slots only** (2026-12-03, user decision): drag and drop is limited to the New Pair Light and Dark slots, one image each. Gallery and empty-state drops, details-preview drops, 2-image dialog drops and the Swap button were removed from scope.
- **Accepted image formats** (2026-12-04, from spike S13 on Ubuntu 26.10 / GNOME Shell 51). The test images were set with `gsettings` for both keys and checked by eye. GTK was checked with a scaled `GdkPixbuf` decode and `Gdk.Texture.new_from_filename`.

  | Format | Sniffed content type | GTK preview | Shell draws it | Accepted |
  |---|---|---|---|---|
  | JPEG | `image/jpeg` | yes | yes | yes |
  | PNG | `image/png` | yes | yes | yes |
  | WebP | `image/webp` | yes | yes | yes |
  | HEIC/HEIF | `image/heif`, `image/heic` | yes | yes | yes |
  | JPEG XL | `image/jxl` | yes | yes | yes |
  | TIFF | `image/tiff` | yes | yes | yes |
  | BMP | `image/bmp` | yes | yes | yes |
  | SVG | `image/svg+xml` | yes | yes | yes |
  | AVIF | `image/avif` | yes | **no** | **no** |

  `core::images::is_supported` accepts exactly the "yes" rows, decided by the sniffed content type and not by the extension. AVIF and any other type are rejected with a message naming the format, for example "AVIF images can't be used as wallpaper by GNOME Shell". There is no conversion (out of scope).
- **Size limits** (2026-12-04, from S13). Shell drew 8K (7680×4320) and 16K (15360×8640) JPEGs. In GTK, the 16K JPEG decoded to a thumbnail in about 1 s, with a peak of about 440 MiB. Limits: at most **16384 px** per side (a common GPU texture limit, just above the largest tested image) and at most **200 MB** per file (the same as the S09 archive limit). Larger images are rejected with a message. Dimensions are read from the image header (`GdkPixbuf::Pixbuf::file_info`), never by a full decode.
