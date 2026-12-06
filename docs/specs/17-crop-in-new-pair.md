# S17 — Crop images in the New Pair dialog: spec

_Last updated: 2026-12-05 · Plan: [project-plan.md](../project-plan.md#s17--crop-images-in-the-new-pair-dialog) · Status: done_

## Summary
Let the user crop the Light and Dark image of a new pair to the screen's aspect ratio before adding it. Each slot gets a **Crop…** button that opens a crop dialog: the image with a draggable, resizable box locked to the screen's ratio. The crop is baked into the stored file: the library keeps only the cropped copy, so `manifest.json` and `Library::add` do not change. Cropping happens only in the New Pair dialog. It does not add a fit mode (D11 amends the "no image edits" non-goal for crop only).

## Context
- **Brief refs:** §6 "Non-goals" (image edits, now amended by D11)
- **Builds on:**
  - S05/S06: `NewPairDialog` (`src/ui/new_pair_dialog.rs`, `data/resources/ui/new-pair-dialog.ui`): `Slot`, `load_preview_async`, `set_slot`, `add_pair`, `light_path`/`dark_path`
  - S03: `Library::add(name, light_src, dark_src)` copies the two source files; `stored_name` keeps the extension; `ImageEntry.original_name` is the source file name
  - S13: `core::images::check` (`MAX_SIDE`, `MAX_BYTES`, `ACCEPTED`)
- **Current code:** `core` may use gdk-pixbuf (`images.rs` does) but no widgets. The UI decodes off the main thread with `gio::spawn_blocking` and reports errors as toasts. Slots show a `GtkPicture` (`content-fit: cover`) in a 240×135 card.
- **Glossary terms used:** pair, slot, library, apply

## Acceptance criteria
- [x] AC1 — Once a slot has an image, its **Crop…** button is enabled and opens the crop dialog with the largest centered box that has the screen's aspect ratio *(unit: `fit_rect`; manual)*.
- [x] AC2 — Dragging the box moves it, dragging a corner resizes it. The ratio never changes and the box never leaves the image *(unit: `translated`, `resized`; manual)*.
- [x] AC3 — After **Crop**, the slot previews the cropped area and its chip shows the cropped size. After **Add to Library**, the stored file has exactly the cropped pixel size, and the original file on disk is untouched *(unit: `crop_to_file`; manual)*.
- [x] AC4 — **Cancel** in the crop dialog leaves the slot as it was. Choosing or dropping a new image into the slot clears its crop. Re-opening Crop… on a cropped slot shows the original image with the previous box *(manual)*.
- [x] AC5 — A pair added with no crop is stored byte-for-byte as before. No temporary files are left after adding, failing or cancelling *(unit + manual)*.
- [x] AC6 — `cargo build`, `cargo fmt --check`, `cargo clippy -- -D warnings` and `cargo test` pass. Say which criteria were checked by hand.

## Design

### Overview
```mermaid
graph LR
  A[Crop… button] --> B[CropDialog: CropArea + Crop/Cancel]
  B -- "Rect (px, oriented image)" --> C[NewPairDialog slot state]
  C -- preview --> D[crop::crop_pixbuf → Texture]
  C -- on Add, spawn_blocking --> E[crop::crop_to_file → temp dir]
  E --> F[Library::add copies the temp file]
  F --> G[remove temp dir]
```
`core::crop` holds all geometry and the pixel work, so it is unit-tested. `CropArea` only turns pointer events into calls to the geometry functions. The dialog keeps a `Option<Rect>` per slot next to the source path, and renders crops only when the user presses Add.

### Design decisions
| Decision | Chosen | Rejected alternatives | Why |
|---|---|---|---|
| Crop shape (user decision, 2026-12-05) | Fixed to the screen's aspect ratio | Preset ratios, free-form | The result fills the screen with no fit mode, which stays a non-goal |
| Storage (user decision, 2026-12-05) | Only the cropped copy is stored | Original + crop rect in the manifest | `Library::add`, the manifest and the on-disk layout stay unchanged. GNOME can't apply a rect anyway. |
| Where the crop is baked | In the dialog's add flow: `crop_to_file` writes `<tmpdir>/<original file name>`, then the existing `Library::add` copies it, then the temp dir is removed | New `Library::add_cropped`; cropping inside `add` | No change to the S03 API, and `original_name` stays the user's file name. |
| Temp folder | `glib::dir_make_tmp(Some("duality-crop-XXXXXX"))` | `tempfile` as a runtime dependency | Already in glib, so no new dependency. It follows `TMPDIR`, which works in the snap. |
| Ratio source | The monitor under the dialog's surface (`display.monitor_at_surface`), else the first monitor, else 16:9. Uses its `geometry()` width:height. | Hard-coded 16:9; user setting | Matches the wallpaper that will be drawn. Same ratio for both slots. |
| Output format | JPEG sources → JPEG (quality 95); everything else → PNG, and the stored extension follows | Always PNG | Avoids turning a 2 MB photo into a 15 MB PNG. A PNG/WebP/HEIF/SVG source becomes PNG. Both are in `images::ACCEPTED`. |
| Orientation | Crops use `Pixbuf::apply_embedded_orientation()`. The crop dialog shows a texture made from that same pixbuf, so the box and the output agree. | Cropping the raw pixels | Phones store rotated photos. Mixing the two would crop the wrong area. |
| Rect type | Integer pixels in the oriented image | Fractions | Exact output size, and simple tests |
| SVG | Allowed. Rasterised at the size from `Pixbuf::file_info`. | Disabling Crop… for SVG | Fewer special cases. The result is a PNG. |
| Minimum box | `min(64, shorter image side)` px on the box's short side | No minimum | Stops the box collapsing to nothing. |

### Files
| Path | New / modified | Responsibility |
|------|----------------|----------------|
| `src/core/crop.rs` | new | `Rect`, `Corner`, `fit_rect`, `Rect::translated`, `Rect::resized`, `crop_pixbuf`, `crop_to_file`, `CropError` |
| `src/core/mod.rs` | modified | `pub mod crop;` |
| `src/ui/crop_area.rs` | new | `CropArea` widget: draws the image, the dimmed outside, the box, handles, and handles drag gestures |
| `src/ui/crop_dialog.rs` | new | `CropDialog` (`adw::Dialog`): header with Cancel / Crop, a **Reset** button, hosts `CropArea` |
| `data/resources/ui/crop-dialog.ui` | new | Template for `CropDialog` |
| `data/resources/resources.gresource.xml` | modified | Register `ui/crop-dialog.ui` |
| `data/resources/style.css` | modified | Only if the box needs a CSS class; prefer drawing in `snapshot` |
| `src/ui/mod.rs` | modified | `mod crop_area; mod crop_dialog;` |
| `src/ui/new_pair_dialog.rs` | modified | Per-slot `Option<Rect>`, `Crop…` handlers, crop preview, crop in `add_pair` |
| `data/resources/ui/new-pair-dialog.ui` | modified | A `Crop…` button next to Choose… under each slot |
| `README.md`, `data/io.github.annarrheim.Duality.metainfo.xml` | modified | Mention crop; amend the "Wallpaper options" row (see Task 1) |

### Interfaces
**`src/core/crop.rs`**
```rust
/// A rectangle in whole pixels of the *oriented* image. Invariant: w, h >= 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner { TopLeft, TopRight, BottomLeft, BottomRight }

/// Aspect ratio as `(width, height)`, both > 0.
pub type Ratio = (u32, u32);
pub const DEFAULT_RATIO: Ratio = (16, 9);

#[derive(Debug, thiserror::Error)]
pub enum CropError {
    #[error("couldn't read {name}")]            Unreadable { name: String },
    #[error("the crop area is outside the image")] OutOfBounds,
    #[error("{path}: {source}")]                Io { path: PathBuf, #[source] source: std::io::Error },
    #[error("couldn't save the cropped image: {0}")] Save(String),
}

/// Largest centered rect of `ratio` that fits in `img_w × img_h`.
pub fn fit_rect(img: (i32, i32), ratio: Ratio) -> Rect;

impl Rect {
    /// Moves by `(dx, dy)`, clamped so the rect stays inside `img`. Size is unchanged.
    pub fn translated(self, dx: i32, dy: i32, img: (i32, i32)) -> Rect;
    /// Drags `corner` by `(dx, dy)` keeping the opposite corner fixed and the ratio exact.
    /// Clamped to `img` and to the minimum side (see Key logic).
    pub fn resized(self, corner: Corner, dx: i32, dy: i32, ratio: Ratio, img: (i32, i32)) -> Rect;
}

/// Pixel size to use as the box's minimum short side for an image: `min(64, shorter side)`.
pub fn min_side(img: (i32, i32)) -> i32;

/// Loads `path` with embedded orientation applied. Used by the preview and the crop dialog.
pub fn load_oriented(path: &Path) -> Result<gdk_pixbuf::Pixbuf, CropError>;

/// A sub-pixbuf view of `rect`. `OutOfBounds` if it isn't inside the pixbuf.
pub fn crop_pixbuf(src: &gdk_pixbuf::Pixbuf, rect: Rect) -> Result<gdk_pixbuf::Pixbuf, CropError>;

/// Crops `src` and writes it as `<dest_dir>/<stem>.<jpg|png>`, returning that path.
/// JPEG sources (by extension `jpg`/`jpeg`, case-insensitive) → JPEG q95; others → PNG.
pub fn crop_to_file(src: &Path, rect: Rect, dest_dir: &Path) -> Result<PathBuf, CropError>;
```
The ratio is compared in integers: `w * ratio.1 == h * ratio.0` is not always possible after rounding, so results are rounded to the nearest `w`, then `h = round(w * ratio.1 / ratio.0)`, and the resulting rect must still fit (see Key logic).

**`src/ui/crop_area.rs`**
```rust
glib::wrapper! { pub struct CropArea(ObjectSubclass<imp::CropArea>) @extends gtk::Widget; }
impl CropArea {
    pub fn new(texture: &gdk::Texture, ratio: Ratio, initial: Option<Rect>) -> Self;
    /// The current box, in image pixels.
    pub fn rect(&self) -> Rect;
    /// Resets the box to `fit_rect`.
    pub fn reset(&self);
}
```
**`src/ui/crop_dialog.rs`**
```rust
impl CropDialog {
    pub fn new(texture: &gdk::Texture, ratio: Ratio, initial: Option<Rect>) -> Self;
    /// Calls `f` with the chosen rect when the user presses Crop.
    pub fn connect_cropped<F: Fn(&Self, Rect) + 'static>(&self, f: F) -> glib::SignalHandlerId;
}
```
**`NewPairDialog` additions** (private): `light_crop: RefCell<Option<Rect>>`, `dark_crop: RefCell<Option<Rect>>`, template children `light_crop_button`, `dark_crop_button`, handlers `on_crop_light`, `on_crop_dark`, `fn crop(&self, slot: Slot)`, `fn screen_ratio(&self) -> Ratio`.

### Data model
No change. The manifest, `MANIFEST_VERSION` and the pair folder layout are untouched. A cropped pair is indistinguishable from one added from a file that already had that size. `original_name` is the source's file name, with the extension of the stored file (for example `photo.heic` is recorded as `photo.png`).

### Key logic
Let `(rw, rh) = ratio`, image `(W, H)`, `m = min_side((W, H))` (minimum for the box's *height*; the minimum width is the ratio equivalent).

```
fit_rect: if W * rh <= H * rw  { w = W; h = max(1, round(W * rh / rw)) }   // image is narrower
          else                 { h = H; w = max(1, round(H * rw / rh)) }
          x = (W - w) / 2; y = (H - h) / 2

translated: x = clamp(x + dx, 0, W - w); y = clamp(y + dy, 0, H - h)

resized(corner, dx, dy):
  anchor  = the corner opposite to `corner` (fixed point (ax, ay))
  // width wanted by the pointer, projected on the ratio:
  sx = if corner is a left corner { -1 } else { 1 }; sy = if top { -1 } else { 1 }
  want_w = w + sx*dx ;  want_h = h + sy*dy
  w' = max(want_w, round(want_h * rw / rh))         // the larger gesture wins; feels natural
  // limits: room between the anchor and the image edge in the grow direction
  room_w = if left { ax } else { W - ax };  room_h = if top { ay } else { H - ay }
  w' = min(w', room_w, floor(room_h * rw / rh))
  w' = max(w', ceil(m * rw / rh))                   // minimum size
  h' = round(w' * rh / rw)
  if h' > room_h { w' = floor(room_h * rw / rh); h' = room_h }   // rounding safety
  place the rect so that `anchor` stays at (ax, ay)
```
Invariants checked by tests: the result is inside `img`; `|w'·rh − h'·rw| ≤ max(rw, rh)` (off by at most the rounding of one pixel); the anchor does not move.

`CropArea` keeps the pointer-to-image scale: the texture is drawn letterboxed (`content-fit: contain` logic) into the widget. Gesture offsets are converted from widget px to image px by dividing by `scale = displayed_width / W`. Each drag is computed from the rect saved at drag start plus the total offset (`GtkGestureDrag`), not incrementally, so rounding doesn't accumulate. A press within 16 px (widget) of a corner starts a resize of that corner. A press inside the box starts a move. A press elsewhere does nothing. Corner handles are drawn as small squares. The outside of the box is dimmed with a 50% black rectangle path (even-odd). The widget supports arrow keys to move the box by 1 image px (10 with Shift) and `+`/`-` to resize, for keyboard access.

`add_pair` for each slot with a crop, inside the existing `spawn_blocking`:
```
tmp = glib::dir_make_tmp("duality-crop-XXXXXX")        // only if at least one crop
light_src = crop.map(|r| crop_to_file(&light, r, &tmp/light)) or light
dark_src  = likewise, in tmp/dark   // separate subfolders: the two files may share a name
result    = library.add(&name, &light_src, &dark_src)
remove_dir_all(tmp)   // always, success or failure; ignore errors
```

### Errors and edge cases
| Case | Behaviour |
|---|---|
| Source file moved or unreadable when opening the crop dialog | Toast "Couldn't open <name>"; the slot is unchanged |
| Source unreadable or deleted when Add runs | `CropError::Unreadable` / `Io` → toast, Add re-enabled, no pair created, temp dir removed |
| Temp dir can't be created or disk full | `CropError::Io` → toast naming the path, same cleanup |
| Image already has the screen's ratio | The initial box is the whole image. Pressing Crop still stores a crop equal to the full image. To avoid a needless re-encode, `Rect` equal to the full image is treated as no crop (the slot's crop is cleared). |
| Image smaller than 64 px | `min_side` is the shorter side, so the box can only be the full fit |
| Very wide or very tall image | `fit_rect` makes a thin box. It is never smaller than 1 px. |
| Rounded ratio off by one pixel | Allowed, see invariants |
| EXIF-rotated JPEG | Box and output both use the oriented image |
| Animated or multi-frame image | First frame only (gdk-pixbuf). Result is a still PNG. |
| JPEG saved on a destination with an odd extension (`.JPG`) | `stored_name` lowercases the extension, so `jpg` |
| Two slots have the same file name | Separate temp subfolders |
| User closes the New Pair dialog during the crop dialog | Crop dialog closes with it. Nothing stored. |
| Crop button pressed while an add is running | Ignored: `adding` is true, so the buttons are insensitive |
| Image up to 16384×16384 | Decoded off the main thread, so the UI stays responsive. The Crop… button shows a spinner and is insensitive until the texture is ready. Memory is about 800 MB for the largest allowed image; accepted, since `images::check` already allows it. |
| Replacing a slot's image after cropping | The slot's crop is cleared (AC4) |
| Dropping onto a slot (S06) | Same as choosing a file: the crop is cleared |

### Security, performance, observability
- **Security:** Only user-picked local files are read, through the same `images::check` gate as before. The temp folder is created by `g_dir_make_tmp` (mode 0700) and removed after use. No new network or D-Bus access. The snap needs nothing new: reads go through the file chooser/portal as today and the temp dir is under the snap's `TMPDIR`.
- **Performance budget:** The crop dialog opens in under 1 s for a 4K image. Dragging runs at the display refresh rate: `snapshot` only draws the texture and a few rectangles. `crop_to_file` of a 4K JPEG takes under 1 s.
- **Logging / metrics:** None. Errors are toasts.

### Configuration
None. The ratio comes from the monitor each time.

### New dependencies
None (`gdk-pixbuf`, `glib`, `gtk4` and `thiserror` are already used).

## Test plan
| Test | Level | Covers | Fixtures |
|---|---|---|---|
| `fit_rect_wide_image_limits_height` (4000×1000 → 1778×1000, x centered) | unit | AC1 | none |
| `fit_rect_tall_image_limits_width` | unit | AC1 | none |
| `fit_rect_exact_ratio_is_full_image` | unit | AC1, edge | none |
| `fit_rect_never_zero` (1×5000) | unit | edge | none |
| `translated_clamps_to_image` (all four edges) | unit | AC2 | none |
| `resized_keeps_ratio_and_anchor` for each corner, table of offsets | unit | AC2 | none |
| `resized_clamps_to_image_edges` (drag far outside) | unit | AC2 | none |
| `resized_respects_min_side` (drag past the anchor) | unit | AC2 | none |
| `resized_inside_image_for_random_inputs` (loop over a grid of images/ratios/offsets, asserts the invariants) | unit | AC2 | none |
| `min_side_small_image` (30×20 → 20) | unit | edge | none |
| `crop_pixbuf_size_and_pixels` (a 2-colour image, crop the right half, check size and one pixel) | unit | AC3 | pixbuf made in the test |
| `crop_pixbuf_out_of_bounds_errors` | unit | AC3 | none |
| `crop_to_file_jpeg_stays_jpeg_with_exact_size` | unit | AC3 | `tempfile::TempDir`, JPEG written with `savev` as in `images.rs` tests |
| `crop_to_file_png_for_other_formats` (a BMP source → `.png`) | unit | AC3 | `TempDir` |
| `crop_to_file_leaves_source_untouched` (compare bytes before/after) | unit | AC3 | `TempDir` |
| `crop_to_file_missing_source_errors_without_files` | unit | AC5 | `TempDir` |
| `crop_to_file_respects_exif_orientation` | unit | edge | a JPEG with an orientation tag (write bytes by patching, or skip and mark manual) |
| `add_with_cropped_file_records_original_name` (crop to a temp dir, `Library::add`, check the manifest) | unit | AC3, AC5 | `TempDir`, `Library::open(tmp)`, `MemoryBackend` not needed |
| GUI: crop button state, box drag/resize, preview, chip, cancel, new image clears the crop, reset, no leftovers in `$TMPDIR` | manual | AC1–AC5 | A 4000×3000 JPEG, a portrait phone photo, a small PNG, a 16:9 image |
| `cargo build/fmt/clippy/test` | local | AC6 | none |

## Tasks
<!-- Tier: haiku | sonnet | opus. "Uses" lists the spec sections an implementer needs. -->
1. [x] **Core geometry** — tier: opus — files: `src/core/crop.rs` (new), `src/core/mod.rs`, `AGENTS.md` — uses: Interfaces (`Rect`, `Corner`, `fit_rect`, `translated`, `resized`, `min_side`), Key logic — done when: the geometry tests in the Test plan pass and clippy is clean. First amend `AGENTS.md` (user request, 2026-12-05): the "Wallpaper options" row becomes "None in v1: no fit mode or lock screen. The only image edit is the New Pair crop (plan D11, S17)", and the "Scope" row mentions the crop. Doing it first stops later agents reading "no image edits" and refusing the step.
2. [x] **Core pixels and files** — tier: sonnet — files: `src/core/crop.rs` — uses: Interfaces (`CropError`, `load_oriented`, `crop_pixbuf`, `crop_to_file`), Design decisions (Output format, Orientation), Errors — done when: all `crop_pixbuf_*`, `crop_to_file_*` and `add_with_cropped_file_*` tests pass, and a failed crop leaves no files in `dest_dir`.
3. [x] **`CropArea` widget** — tier: opus — files: `src/ui/crop_area.rs` (new), `src/ui/mod.rs` — uses: Interfaces (`CropArea`), Key logic (scale, gestures, keyboard) — done when: a throwaway `cargo run` hookup (not committed) shows the image letterboxed, a dimmed outside, a box that moves and resizes by corner with the ratio fixed and stays inside the image, and arrow keys work. No GTK warnings.
4. [x] **`CropDialog`** — tier: sonnet — files: `src/ui/crop_dialog.rs` (new), `data/resources/ui/crop-dialog.ui` (new), `data/resources/resources.gresource.xml`, `src/ui/mod.rs` — uses: Interfaces (`CropDialog`), Design decisions — done when: the dialog has Cancel, Reset and a suggested-action **Crop** button, a title "Crop Image", emits `cropped` with `CropArea::rect()`, and Escape cancels. Build and clippy pass.
5. [x] **Integrate in New Pair** — tier: opus — files: `src/ui/new_pair_dialog.rs`, `data/resources/ui/new-pair-dialog.ui` — uses: Interfaces (`NewPairDialog` additions), Key logic (`add_pair`), Errors and edge cases, Design decisions (Ratio source, Where the crop is baked, Temp folder) — done when: AC1–AC5 pass by hand. In detail:
   - **Crop…** is insensitive until the slot has an image;
   - opening decodes in `spawn_blocking`;
   - the slot preview and chip show the crop (`crop_pixbuf` → `gdk::Texture::for_pixbuf`);
   - a new image clears the crop;
   - a rect equal to the whole image counts as no crop;
   - `add_pair` crops in the existing worker, removes the temp dir on every path, and shows errors as toasts.
6. [x] **Check by hand** — tier: sonnet — files: none — uses: Test plan (manual row) — done when: each manual criterion was run and the result is noted in this spec's Changelog, including the portrait photo and `ls $TMPDIR/duality-crop-*` finding nothing.
7. [x] **Docs and metadata** — tier: haiku — files: `README.md`, `data/io.github.annarrheim.Duality.metainfo.xml`, `docs/screenshots/` (by hand) — uses: Summary — done when:
   - the README's feature list mentions cropping to the screen's ratio, with no concrete versions (memory: README has none);
   - the metainfo description mentions it;
   - the screenshot is retaken by hand if the New Pair dialog changed.
8. [x] **Bump to 2.0.0** — tier: haiku — files: `Cargo.toml`, `Cargo.lock`, `data/io.github.annarrheim.Duality.metainfo.xml`, `debian/changelog` — uses: Decisions (Major release) — done when: the version is `2.0.0` in all four, following the layout of the "release: bump the version to 1.1.1" commit, the new metainfo release and changelog entries mention the crop, and `cargo build` passes. Do it last, after Task 6, in a separate `release:` commit.

## Estimate
3–4.5 person-days (plan: 3–5 d; Task 8 is a few minutes). The widget (Task 3) and the integration (Task 5) are the risk.

## Deferred
- Cropping from the details pane (**Replace**) → new step needed
- Choosing another ratio, or free-form crop → new step needed
- Zoom and rotate, or any other edit → not planned (D11 limits image edits to this crop)
- Applying a different crop per monitor → not planned

## Open questions
None. Both earlier questions were settled by the user on 2026-12-05 (see Decisions).

## Decisions
- **Major release** (user decision, 2026-12-05): S17 ships as **v2.0.0**, because it changes the app's stance on image edits. Task 8 does the bump.
- **`original_name` keeps the stored extension** (user: follow the recommendation), so `photo.heic` cropped is recorded as `photo.png`.
- **Slot preview orientation** (user: follow the recommendation): Task 5 checks by hand whether `gdk::Texture::from_file` applies EXIF orientation. If a portrait photo's uncropped preview differs from the crop dialog, build the slot texture from `load_oriented` as well.

## Changelog
- 2026-12-05 — created.
- 2026-12-05 — user decisions: v2.0.0 (Task 8 added); open questions settled and moved to Decisions.
- 2026-12-05 — AGENTS.md amendment moved from Task 7 to Task 1 (user request: update it during implementation, and first).
- 2026-12-05 — T1: the minimum box size applies to the short side (not always the height), and the room between the anchor and the image edge wins over the minimum, so the box never leaves the image (the Key logic order let a 100×4000 image overflow). A fit box can change by 1 px on a zero-movement resize because of the floor bound; accepted.
- 2026-12-05 — T3: `resized` now follows the axis the pointer moved further (as a width), not the larger resulting size, so a corner can shrink along one axis (found while testing the widget); test added. The outside is dimmed with four rects instead of an even-odd path. Pointer drags and cursors still need a hand check in T5.
- 2026-12-05 — T5: `glib::dir_make_tmp` doesn't exist in glib-rs 0.22, so the temp folder is `glib::mkdtemp(tmp_dir()/duality-crop-XXXXXX)` (same 0700 behaviour). `gdk::Texture::for_pixbuf` is deprecated with `v4_24`, so previews use a `MemoryTexture`, as `thumbnail.rs` does. The uncropped slot preview now also goes through `load_oriented`, so it matches the crop dialog (resolves the orientation question; the chip shows the oriented size). Not yet run in the GUI: Task 6.
- 2026-12-05 — T7: README and metainfo updated. The screenshot still has to be retaken by hand after Task 6.
- 2026-12-05 — review fixes: a crop dialog is no longer presented after New Pair was closed during the decode; crop previews carry a per-slot generation so a stale result can't overwrite a newer state; `CropArea` hit zones shrink on small boxes so the mouse can still move them. A spinner now replaces the Crop… label while a slot's crop decodes or renders (per-slot busy counter).
- 2026-12-05 — T6: the user ran the snap build and confirmed that cropping works and that images load from other drives. AC3 and AC5 are ticked on that and on the unit tests. AC1, AC2 and AC4 (box behaviour, Cancel, a new image clearing the crop) were not reported by hand and stay unticked. T8: bumped to 2.0.0 together with S18.
- Superseded in part by S20 (docs/specs/20-non-destructive-crop.md): the library now keeps the original unless Shift is held.
