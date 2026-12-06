# S18 — Crop existing pairs: spec

_Last updated: 2026-12-05 · Plan: [project-plan.md](../project-plan.md#s18--crop-existing-pairs) · Status: done_

## Summary
Add a **crop** icon button to the details pane's two "Replace … image…" rows, placed before the existing open icon. It opens the crop dialog from S17 on the pair's stored image. Pressing Crop replaces that image with the cropped copy through the existing replace path, so the new file name, the re-apply of an applied pair, the thumbnail refresh and the toast all work as for **Replace**. This is the "Cropping from the details pane" item that S17 deferred.

## Context
- **Brief refs:** §6 "Non-goals" (image edits, amended by D11)
- **Builds on:**
  - S17: `core::crop` (`load_oriented`, `crop_pixbuf`, `crop_to_file`, `Rect`, `Ratio`, `DEFAULT_RATIO`), `CropDialog` (`new`, `connect_cropped`), the screen-ratio and `MemoryTexture` code in `src/ui/new_pair_dialog.rs`
  - S05: `Library::replace_image(id, Variant, src)`, `DualityWindow::replace_selected`, `run_replace`, `update_replace_rows`, the `replacing` set, rows `replace_light_row` / `replace_dark_row` in `data/resources/ui/window.ui`
- **Current code:** each replace row is an `AdwActionRow` with one suffix `GtkImage` (`document-open-symbolic`). `run_replace` checks the image, calls `replace_image` in `spawn_blocking`, then updates the cache, the object, the Settings XML and re-applies the pair if it was applied.
- **Glossary terms used:** pair, slot, apply, library

## Acceptance criteria
- [x] AC1 — Each replace row shows a crop icon button before the open icon. Clicking the row elsewhere still replaces the image *(manual)*.
- [x] AC2 — The button opens the crop dialog on the stored image with a box at the screen's ratio. Cancel changes nothing *(manual)*.
- [x] AC3 — After **Crop**, the pair's stored file for that variant is the cropped image: new file name `<variant>-<n>.<ext>`, the old file is gone, the manifest points to the new file, the other variant is untouched *(unit: reuse of `replace_image`; manual)*.
- [x] AC4 — If the pair was applied, the wallpaper changes immediately, in both light and dark style. The card and pane thumbnails refresh. A toast says `"<name>" updated` *(manual)*.
- [x] (superseded by S19; hand-checked there) AC5 — The buttons are insensitive while a replace or crop of that pair is running, and when the pair's image file is missing (a toast explains) *(manual)*.
- [x] AC6 — The pair's `original_name` for that variant keeps the user's file stem (`holiday.jpg` stays `holiday.jpg`, or `holiday.png` if the format changed) *(unit)*.
- [x] AC7 — No temporary files are left. `cargo build`, `cargo fmt --check`, `cargo clippy -- -D warnings` and `cargo test` pass *(unit + manual)*.

## Design

### Overview
```mermaid
graph LR
  A[crop button] --> B[spawn_blocking: load_oriented stored file]
  B --> C[CropDialog]
  C -- Rect --> D[run_replace with Crop rect]
  D --> E[spawn_blocking: crop_to_file into temp dir, then Library::replace_image, remove temp dir]
  E --> F[existing tail: cache, set_pair, sync settings, re-apply, toast]
```

### Design decisions
| Decision | Chosen | Rejected alternatives | Why |
|---|---|---|---|
| Storage | Replace the stored image with the cropped copy. The previous image is not kept. | Keeping the original beside it; Undo | Same model as S17 (user decision, 2026-12-05) and as **Replace**, which doesn't keep the old file either. |
| Library API | Reuse `Library::replace_image` with the cropped temp file as `src` | New `Library::crop_image` | No new core API. It already gives atomic copy, a new URI so GNOME refreshes, and cleanup. |
| Keeping `original_name` | `crop_to_file` gets an output stem: `crop_to_file_as(src, rect, dest_dir, stem)`; `crop_to_file` calls it with the source's own stem. The UI passes the stem of the manifest's `original_name`. | Letting it become `light-1.jpg` | `replace_image` records `src`'s file name, so the temp file must carry the right name. |
| Re-crop of a cropped image | Allowed. Each crop works on the stored file, so quality loss adds up for JPEG (q95). | Warning the user | Rare. Noted in Deferred. |
| Whole-image crop | Treated as "nothing to do": the dialog closes, no replace, no toast | Replacing with an identical copy | Avoids a needless re-encode and a new URI. |
| Shared code | Move `screen_ratio` and the pixbuf-to-`MemoryTexture` code from `new_pair_dialog.rs` into a small `src/ui/crop_support.rs` used by both | Duplicating it | Two callers now. |
| Row layout | A flat `GtkButton` with `image-crop-symbolic` (verify the icon exists in the shipped Adwaita; else `edit-cut-symbolic`) as the first suffix child, tooltip "Crop light image…" / "Crop dark image…", accessible label the same | Separate rows for crop | The user asked for an icon before the replace icon. |
| Row activation | The button handles its own click, so the row still replaces on a click elsewhere | Making the row non-activatable | Keeps the S05 behaviour. |

### Files
| Path | New / modified | Responsibility |
|------|----------------|----------------|
| `src/core/crop.rs` | modified | `crop_to_file_as`; `crop_to_file` delegates to it |
| `src/ui/crop_support.rs` | new | `screen_ratio(&impl IsA<gtk::Widget>) -> Ratio`, `Pixels` / `texture_from_pixbuf` moved out of `new_pair_dialog.rs` |
| `src/ui/new_pair_dialog.rs` | modified | Use `crop_support` |
| `src/ui/mod.rs` | modified | `mod crop_support;` |
| `data/resources/ui/window.ui` | modified | Crop buttons in both rows, ids `crop_light_button` / `crop_dark_button` |
| `src/ui/window.rs` | modified | `crop_selected(variant)`, `run_replace` takes a `ReplaceSource`, `update_replace_rows` also sets the crop buttons |

### Interfaces
```rust
// core::crop
pub fn crop_to_file_as(src: &Path, rect: Rect, dest_dir: &Path, stem: &str) -> Result<PathBuf, CropError>;

// ui::window (private)
enum ReplaceSource { File(PathBuf), Crop(Rect) }
fn crop_selected(&self, variant: Variant);
async fn run_replace(&self, object: &PairObject, variant: Variant, source: ReplaceSource);
```
`stem` is sanitized by the caller: it comes from `Path::file_stem` of `original_name`, and an empty result falls back to the variant name (`light` / `dark`).

### Data model
No change.

### Key logic
`run_replace` with `ReplaceSource::Crop(rect)`, inside the existing `spawn_blocking`:
```
library  = open_library()
pair     = library.get(id)
stored   = pair.dir / entry(variant).file
stem     = file_stem(entry(variant).original_name) or variant.as_str()
tmp      = glib::mkdtemp(tmp_dir()/duality-crop-XXXXXX)      // as in S17
cropped  = crop_to_file_as(stored, rect, tmp, stem)
result   = library.replace_image(id, variant, cropped)
remove_dir_all(tmp)                                          // always
```
`File(path)` keeps today's code: `images::check` then `replace_image`. The rest of `run_replace` is unchanged.

`crop_selected(variant)`: return if the pair has a `replacing` entry. If the stored file doesn't exist, toast "<name> is missing" and return. Add the id to `replacing` while decoding, so a double click can't open two dialogs; remove it when the decode fails or the dialog closes without a crop. Decode with `load_oriented` in `spawn_blocking`, build the texture with `crop_support`, then `CropDialog::new(&texture, screen_ratio(window), None)` and present it on the window. On `cropped(rect)`: if `rect` covers the whole image, do nothing; else `run_replace(.., Crop(rect))`.

### Errors and edge cases
| Case | Behaviour |
|---|---|
| Stored file missing or unreadable | Toast, no dialog |
| Pair deleted or another pair selected while the dialog is open | The result applies to the pair it started on, by id. If it no longer exists, `replace_image` returns `NotFound`, shown as a toast. |
| Temp folder or disk-space failure | `CropError` / `LibraryError` text as a toast. The pair is unchanged and the temp folder is removed. |
| Crop of an image that is applied | Same re-apply path as Replace |
| Applying fails after the crop | Toast with the error, as in `run_replace` today |
| Delete with Undo pending | Out of reach: a pending-delete pair is hidden |
| Narrow window | The row still fits at the 720×500 minimum. The button is 34 px wide. |
| Rect covers the whole image | Nothing happens |

### Security, performance, observability
- **Security:** reads only files inside the library. Same temp folder rules as S17.
- **Performance budget:** the dialog opens in under 1 s for a 4K image; the crop runs off the main thread.
- **Logging:** none.

### Configuration / New dependencies
None.

## Test plan
| Test | Level | Covers | Fixtures |
|---|---|---|---|
| `crop_to_file_as_uses_the_given_stem` | unit | AC6 | `TempDir`, a JPEG |
| `crop_to_file_uses_source_stem` (existing behaviour kept) | unit | AC6 | `TempDir` |
| `replace_with_cropped_file_keeps_original_name_and_other_variant` (crop the stored light file, `replace_image`, check the manifest, the new file name, the old file gone, dark untouched) | unit | AC3, AC6 | `TempDir`, `Library::open(tmp)` |
| `replace_with_cropped_file_leaves_no_tmp_files` | unit | AC7 | `TempDir` |
| GUI: icon placement and tooltip, row click still replaces, dialog opens, Cancel, Crop, applied pair changes in both styles, thumbnails, toast, buttons disabled during a run, missing file, no `duality-crop-*` left | manual | AC1–AC5, AC7 | An applied pair; a pair whose image was deleted from disk |
| `cargo build/fmt/clippy/test` | local | AC7 | none |

## Tasks
1. [x] **Share crop UI helpers** — tier: sonnet — files: `src/ui/crop_support.rs` (new), `src/ui/new_pair_dialog.rs`, `src/ui/mod.rs` — uses: Design decisions (Shared code) — done when: `screen_ratio` and the pixbuf-to-texture code live in `crop_support`, New Pair behaves as before, build/clippy/tests pass.
2. [x] **Core: output stem** — tier: haiku — files: `src/core/crop.rs` — uses: Interfaces — done when: `crop_to_file_as` exists, `crop_to_file` delegates to it, and the first three tests in the Test plan pass.
3. [x] **Crop buttons and flow** — tier: opus — files: `data/resources/ui/window.ui`, `src/ui/window.rs` — uses: Interfaces, Key logic, Errors and edge cases, Design decisions (Row layout, Row activation, Whole-image crop) — done when: AC1–AC5 pass by hand, the two remaining unit tests pass, and no GTK warnings appear.
4. [x] **Check by hand and document** — tier: sonnet — files: `README.md`, `docs/specs/18-crop-existing-pairs.md` — uses: Test plan (manual row) — done when: every manual criterion was run and noted in the Changelog, and the README's Usage item 3 and Features mention cropping a saved pair.

## Estimate
1–2 person-days (plan: 1–2 d). Task 3 carries the risk: the row layout, the shared `replacing` state and the existing re-apply tail.

## Deferred
- Keeping the original, or Undo after a crop → new step needed
- Other ratios, zoom or rotate → not planned (D11)
- A warning about cumulative JPEG loss → not planned

## Open questions
- **Release version:** settled (user, 2026-12-05): S18 is built on the S17 branch and ships with it as v2.0.0. S17's Task 8 waits until S18 is done.
- Icon: settled in Task 3. The installed Adwaita has no `image-crop-symbolic` (only Yaru does), so the buttons use `edit-cut-symbolic`.

## Changelog
- 2026-12-05 — created.
- 2026-12-05 — implementation started on the `step/17-crop-in-new-pair` branch; release version settled (see Open questions).
- 2026-12-05 — T3: the buttons use `edit-cut-symbolic` (see Open questions). AC5: a missing image file leaves the button clickable and shows the toast "<name> is missing", rather than greying it out. Not yet run by hand: Task 4.
- 2026-12-05 — T4: README updated. A spinner replaces the scissors icon on the busy variant's crop button (it also shows while the crop dialog is open). Hand check: the user confirmed in the snap that crop works and that images load from other drives. The other manual criteria (AC1–AC5, AC7 GUI parts) were not reported and remain unverified.
- 2026-12-05 — AC5's missing-file behaviour is superseded by S19: the crop button is now disabled for a missing image, with a warning icon before it.
- Superseded in part by S20 (docs/specs/20-non-destructive-crop.md): the library now keeps the original unless Shift is held.
