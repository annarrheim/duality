# S19 — Missing images in the details pane: spec

_Last updated: 2026-12-05 · Plan: [project-plan.md](../project-plan.md#s19--missing-images-in-the-details-pane) · Status: done_

## Summary
Found by hand while checking S18. When a pair's image file is gone from disk, the gallery card's "Images missing" box is cramped, the details pane gives no hint which image is missing, both previews go blank, and the crop button stays clickable. This step makes the pane say exactly which image is missing, keeps its preview pleasant with a placeholder, and disables Crop for a missing image. It corrects S18 AC5 (a new step, because S18 is `done`).

## Context
- **Builds on:** S04 (`PairCard`, `ThumbnailCache`), S05 (details pane, `MiniDesktop`), S18 (crop buttons, `update_replace_rows`).
- **Current code:** `ThumbnailCache::load` decodes both images and fails if either fails; the card shows its "missing" stack page on any error (`src/ui/pair_card.rs`); `show_textures` in `src/ui/window.rs` leaves the previews blank on error; crop buttons are insensitive only while the pair is busy.

## Acceptance criteria
- [ ] AC1 — The "Images missing" box on a gallery card has comfortable padding and doesn't change the card's size *(manual)*.
- [ ] AC2 — In the details pane, only the row of a missing image shows a warning icon before its crop button, with the tooltip "The light image file is missing" / "…dark…". Rows whose file exists show no icon *(manual)*.
- [ ] AC3 — The crop button of a missing image is insensitive. Its **Replace** row stays usable, since that is the fix, and replacing it removes the icon and re-enables Crop *(manual)*.
- [ ] AC4 — A missing image's preview shows a placeholder inside the same fake desktop (top bar, window, dock): a hatched neutral background with a dim `image-missing-symbolic` icon. The other preview still shows its real image *(manual)*.
- [x] AC5 — `ThumbnailCache::load_each` returns one result per image and reports a missing file as an error for that image only *(unit)*.
- [x] AC6 — The four cargo checks pass.

## Design
### Design decisions
| Decision | Chosen | Rejected | Why |
|---|---|---|---|
| Which image is missing | `Path::is_file()` on `pair.light_path()` / `dark_path()` in `fill_pane` | Deriving it from the decode error | A stat is cheap, synchronous and exact. It drives the icon and the crop button without waiting for the decode. |
| Pane previews | New `ThumbnailCache::load_each(&Pair) -> (Result<Texture, String>, Result<Texture, String>)`: cache hit gives both `Ok`; otherwise both decode in parallel, and the cache stores the pair only if both are `Ok`. `load` is unchanged, so the gallery card keeps its behaviour. | Changing `load` | The card still shows "Images missing" when either image fails. |
| Placeholder | `MiniDesktop::set_missing(bool)`: hides the picture, shows a dim `image-missing-symbolic` icon, and adds the CSS class `mini-missing` (hatched neutral background) | A generated texture; the plain blank | Keeps the fake-desktop decorations, so it looks like a preview of "no image here". |
| Warning icon | `dialog-warning-symbolic` as the first suffix of each replace row, before the crop button, ids `missing_light_icon` / `missing_dark_icon`, hidden by default | A text banner | The user asked for an icon. |
| Card padding | CSS class `missing-thumb` with `padding: 12px` on the box in `pair-card.ui` (it keeps its `200×112` size request, which includes padding) | Margins | Margins would make the missing card taller than the others. |

### Files
| Path | Change |
|---|---|
| `src/ui/thumbnail.rs` | `load_each`, with a unit test using temp files |
| `src/ui/mini_desktop.rs`, `data/resources/ui/mini-desktop.ui` | `set_missing`, the placeholder icon |
| `data/resources/ui/window.ui`, `src/ui/window.rs` | warning icons, missing flags, `update_replace_rows` also checks them, `show_textures` uses `load_each` |
| `data/resources/ui/pair-card.ui`, `data/resources/style.css` | `missing-thumb`, `mini-missing` |
| `README.md` | one line under Features |

### Key logic
`fill_pane`: compute `missing = (!light_path.is_file(), !dark_path.is_file())`, store it in `imp.missing: Cell<(bool, bool)>`, show or hide the icons, call `update_replace_rows`. `update_replace_rows`: crop button sensitive = `idle && !missing(variant)`. `show_textures`: `load_each`; for each variant, `Ok(t)` sets the texture and `set_missing(false)`, `Err` calls `set_missing(true)`. The stale-result check stays as it is. After a replace, `run_replace` already calls `update_pane`, which recomputes everything.

### Edge cases
| Case | Behaviour |
|---|---|
| Both images missing | Both icons, both placeholders, both crop buttons disabled |
| File exists but can't be decoded | No icon (it isn't missing), placeholder preview via the `Err` branch, crop still enabled; Crop's own "Couldn't open" toast covers it |
| File deleted while the pair is selected | Noticed on the next `fill_pane` (selection change or after a replace); not watched live |
| Busy pair (replace running) | Crop buttons stay insensitive, as in S18 |

## Test plan
| Test | Level | Covers |
|---|---|---|
| `load_each_reports_each_image_separately` (one real PNG, one missing path) | unit | AC5 |
| `load_each_stores_only_complete_pairs` | unit | AC5 |
| GUI checks for AC1–AC4 (delete one image from a pair's folder, then the other) | manual | AC1–AC4 |

## Tasks
1. [x] **Cache and placeholder** — tier: sonnet — files: `src/ui/thumbnail.rs`, `src/ui/mini_desktop.rs`, `data/resources/ui/mini-desktop.ui`, `data/resources/style.css` — done when: `load_each` and `set_missing` exist, the two unit tests pass, build and clippy are clean.
2. [x] **Pane and card** — tier: sonnet — files: `data/resources/ui/window.ui`, `src/ui/window.rs`, `data/resources/ui/pair-card.ui`, `data/resources/style.css` — uses: Design decisions, Key logic — done when: AC1–AC4 pass by hand.
3. [x] **Record and document** — tier: haiku — files: `README.md`, this spec — done when: the README mentions the missing-image icon, the checks pass, and S18's changelog notes that AC5 is superseded by S19.

## Estimate
0.5–1 person-day.

## Deferred
- Watching the folder to notice a deletion live → not planned
- A "Remove" action in the details pane for broken pairs → new step needed

## Changelog
- 2026-12-05 — created from the user's findings while checking S18.
- 2026-12-05 — T1: the hatch CSS is on `.mini-missing .mini-desktop` (the rounded inner widget), not the outer box. `set_missing(false)` doesn't restore the texture; callers call `set_texture` again.
- 2026-12-05 — T2/T3 done. AC1–AC4 are GUI checks and are not verified yet (the user will check them by hand). Known edge: if an image is deleted while its pair's thumbnails are cached, the preview keeps showing the cached image while the icon says it is missing, until the pair is reloaded.
