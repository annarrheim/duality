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

## Interfaces (pinned for implementation)
**`core::images`** (`src/core/images.rs`, with no GTK widgets; `gio` and `gdk-pixbuf` are allowed):
```rust
pub const MAX_SIDE: i32 = 16_384;
pub const MAX_BYTES: u64 = 200_000_000;
pub const ACCEPTED: &[&str] = &["image/jpeg", "image/png", "image/webp", "image/heif", "image/heic",
                                "image/jxl", "image/tiff", "image/bmp", "image/svg+xml"];
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageInfo { pub content_type: String, pub width: i32, pub height: i32 }
#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    #[error("{path}: {source}")] Io { path: PathBuf, #[source] source: std::io::Error },
    #[error("{name} isn't an image")] NotAnImage { name: String },
    #[error("{format} images can't be used as wallpaper by GNOME Shell")] Unsupported { format: String },
    #[error("{name} is too large ({width}×{height}), the limit is 16384 px per side")] TooLarge { name: String, width: i32, height: i32 },
    #[error("{name} is larger than 200 MB")] FileTooBig { name: String },
    #[error("couldn't read {name}")] Unreadable { name: String },
}
pub fn is_supported(content_type: &str) -> bool;            // exact match against ACCEPTED
pub fn check(path: &Path) -> Result<ImageInfo, ImageError>;
```
`check` runs these steps in order:
1. Read `fs::metadata`; an error becomes `Io`.
2. A size above `MAX_BYTES` is `FileTooBig`.
3. Sniff the content type from the bytes only: read the first 4096 bytes (an error becomes `Io`), then call `gio::content_type_guess(None::<&str>, &head)`. Then call `gio::content_type_get_mime_type`. The file name is never used, so a renamed file is judged by its content (changed 2026-12-04, review).
4. A type that isn't `image/*` is `NotAnImage`.
5. An `image/*` type that isn't accepted is `Unsupported`. `format` is the subtype after `image/`, in upper case, minus any `x-` prefix or `+suffix`.
6. Read the dimensions with `gdk_pixbuf::Pixbuf::file_info`; `None` is `Unreadable`.
7. A side above `MAX_SIDE` is `TooLarge`.

`name` is the file name, lossily converted. It is called on worker threads only.

**`ui::dnd`** (`src/ui/dnd.rs`):
```rust
pub enum DropError { NotLocal, TooMany, Empty }   // Display: "Only local files can be dropped",
                                                  // "Drop one image per slot", "Nothing to drop"
pub fn file_from_drop(value: &glib::Value) -> Result<PathBuf, DropError>; // gdk::FileList or gio::File
pub fn attach(widget: &impl IsA<gtk::Widget>, on_drop: impl Fn(Result<PathBuf, DropError>) + 'static);
```
`attach` adds a `gtk::DropTarget` (`gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY)` with `set_types(&[gdk::FileList::static_type(), gio::File::static_type()])`):
- `enter` adds the `drop-target` CSS class and returns `COPY`;
- `leave` removes the class;
- `drop` removes the class, calls `on_drop(file_from_drop(value))` and returns `true`.

**Intake:**
- `NewPairDialog::load_preview(slot, path)` runs `images::check(&path)` inside its `spawn_blocking`, before decoding. An error shows a toast with `err.to_string()`, and the slot is unchanged.
- Each slot's preview area (the overlay holding the placeholder and preview) gets `dnd::attach`:
  - `Ok(path)` calls `load_preview(slot, path)`, the same path as **Choose…**, so the name pre-fill also applies;
  - `Err(e)` shows `e.to_string()` as a toast.
- The details pane's replace (`window.rs`) runs `images::check` in its `spawn_blocking` before `replace_image`, and shows the error as a toast.

**CSS** (`style.css`), matching the mockup:
```css
.drop-target { outline: 2px dashed var(--accent-color); outline-offset: -2px;
               background-color: color-mix(in srgb, var(--accent-bg-color) 12%, transparent); }
```

## Tasks
1. [x] **`core::images`**: tier: sonnet. Files: `src/core/images.rs` (new) and `src/core/mod.rs`. Uses: Interfaces (core::images), Decisions (Accepted image formats, Size limits). Done when the unit tests below pass:
   - a JPEG and a PNG are accepted, with their dimensions;
   - an AVIF-signature file is rejected as `Unsupported`;
   - a `.txt` file is `NotAnImage`;
   - a 16385×1 PNG is `TooLarge`;
   - a missing file is `Io`.
2. [x] **`ui::dnd`, CSS and wiring**: tier: sonnet. Files: `src/ui/dnd.rs` (new), `src/ui/mod.rs`, `data/resources/style.css`, `src/ui/new_pair_dialog.rs`, `src/ui/window.rs`. Uses: Interfaces (ui::dnd, Intake). Done when:
   - both slots accept a drop, with the hover class;
   - `load_preview` and the details-pane replace both run `images::check` first;
   - build, fmt, clippy and test pass.

## Acceptance criteria
- [x] Dragging one image from Files onto the Dark slot fills it, with the highlight showing while hovering
- [x] Dropping an image onto the empty Light slot pre-fills the name, as **Choose…** does
- [x] Dropping a `.txt` file or two images onto a slot shows a rejection toast and changes nothing
- [x] Formats outside S13's list are rejected with a clear message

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
- **Validation in the UI intake, not in `Library`** (2026-12-04). `images::check` runs where files enter the app: the New Pair slot intake (shared by **Choose…** and drops) and the details-pane replace. `Library::add` and `replace_image` stay format-agnostic, and their tests keep fake image bytes. The CLI (S08) calls `images::check` itself before `add`.

## Changelog
- 2026-12-04: tasks tiered and interfaces pinned. `is_supported` takes a content type, and `check(path)` does the whole validation. The single-file helper is `file_from_drop`. **Choose…** and replace now validate formats too, through the shared intake.
- 2026-12-04, review fixes:
  - `check` sniffs the content type from the first 4 KiB only. GIO's `standard::content-type` trusts a known extension, so an AVIF renamed `.png` passed.
  - Intake errors raised while the New Pair dialog is open show in the dialog's own `AdwToastOverlay`. The window's overlay sits behind the dialog, so those toasts showed dimmed. Success toasts after the dialog closes still go to the window.
  - Accepted as minor: a second file dropped or chosen on a slot while the first is still loading replaces the pending load, so a valid first image is dropped without a message.
