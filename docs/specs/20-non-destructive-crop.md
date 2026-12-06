# S20 — Non-destructive crop: spec

_Last updated: 2026-12-06 · Plan: [project-plan.md](../project-plan.md#s20--non-destructive-crop) · Status: done_

## Summary
Crop keeps the full original by default. The library stores the cropped file GNOME uses **and** the original, and the manifest records the crop box, so a saved pair can be re-cropped later from the original with its previous box. Holding **Shift** when pressing **Crop** in the crop dialog makes that crop destructive: only the cropped image is kept, as S17 and S18 do today. This applies to both flows (New Pair dialog and the details pane). The manifest goes to version 2 for pairs that keep an original (D12).

## Context
- **Brief refs:** §6 "Non-goals" (the crop stays the one allowed image edit, D11).
- **Builds on:**
  - S03 (`Library`, `Manifest`, `ImageEntry`, atomic manifest writes)
  - S17 (`core::crop`, `CropDialog`, the New Pair crop state)
  - S18 (`replace_cropped`, `ReplaceSource::Crop`, the busy and spinner handling in `window.rs`)
  - S19 (missing detection looks only at the stored `light`/`dark` file)
- **Current code:**
  - `ImageEntry { file, original_name }` is the only per-image record. `Manifest::from_json` accepts only `MANIFEST_VERSION` (1).
  - `Library::replace_image` writes a **new** file name `<variant>-<n>.<ext>` so GNOME sees a new URI, then deletes the old file. Re-cropping must keep that rule.
  - The New Pair dialog keeps `light_crop` / `dark_crop: RefCell<Option<Rect>>` and bakes the crops in `add_cropped` into a temporary folder before `Library::add`.
  - `CropDialog` emits `cropped(x, y, w, h)`; the details pane opens it on the stored image and calls `replace_cropped`.
  - Tests use `tempfile::TempDir`; library tests write plain bytes as image files (no decoding needed).
- **Glossary terms used:** pair, variant (light/dark), library, stored image, crop box.

## Acceptance criteria
This step is new, so the criteria are defined here and copied to the plan.
- [x] AC1 — A plain **Crop** in the New Pair dialog stores the cropped image **and** the original copy; the slot, the wallpaper and the file GNOME uses are the cropped copy.
- [x] AC2 — A plain **Crop** on a saved pair keeps (or creates) the original, and re-opening Crop on that image shows the **original** with the previous box.
- [x] AC3 — **Shift held when pressing Crop** stores only the cropped image and removes any kept original, in both flows. While Shift is down the dialog shows a warning hint and the Crop button turns destructive.
- [x] AC4 — A crop covering the whole original on a pair that keeps one restores the original (the cropped copy and the record are removed). Replace with a new file also drops the old original.
- [x] AC5 — Pairs created before this step (manifest v1) load and work unchanged; manifests are written as v1 unless an original is kept, and a pair is never left half-written (no temp files left on failure).
- [x] AC6 — The four cargo checks pass; the new core code is unit-tested.

## Design

### Overview
```
New Pair "Crop"   ─▶ CropDialog ─cropped(rect, destructive)─▶ slot state {rect, keep_original}
Add to Library    ─▶ bake crops in temp dir ─▶ Library::add_with_sources(name, light, dark)
                       keep_original: stores the cropped file (as light.<ext>) + the full original (light-orig.<ext>)
Details "Crop"    ─▶ decode Pair::crop_source_path(variant) ─▶ CropDialog(initial = stored crop)
                  ─cropped(rect, destructive)─▶ replace_cropped (bakes from the source)
                       ─▶ Library::replace_with_crop(id, variant, cropped, CropMode)
```
On disk, a pair that keeps an original looks like:
```
pairs/<id>/manifest.json   (version 2)
           light-3.jpg      cropped; what GNOME uses (entry.file)
           light.jpg        the full original (entry.source.file)
           dark.png         never cropped: no source
```
The original keeps its name for the life of the pair; the cropped file gets a fresh `<variant>-<n>` name on every crop, like `replace_image`.

### Design decisions
| Decision | Chosen | Rejected alternatives | Why |
|----------|--------|-----------------------|-----|
| Where the original lives | Next to the cropped file, referenced by `ImageEntry.source` | Re-reading the user's original path | S03 copies images on purpose: originals on other drives or deleted must not matter |
| Which file GNOME uses | The cropped file (`entry.file`) | Crop at render time | GNOME only reads files; `light_path()`, the gnome-properties XML, thumbnails and S19 stay unchanged |
| Manifest version | v2 introduces `source`. A manifest is written as **v2 only when an image has a source**, else v1 (user chose "bump to 2") | Always write v2 | Pairs without an original stay readable by the v1.x/v2.0.0 builds that share the library (snap and `.deb`). `from_json` accepts 1 and 2 |
| Who bakes the crop pixels | The UI (as now, in a temp folder); the library only copies files | Library decodes and crops | Keeps `Library` free of decoding and its tests free of real images |
| Shift detection | Shift state tracked by a key controller on the dialog (`modifiers` signal) **or** `gtk::current_event_state()` at the click, whichever says Shift | Sticky "Shift at any time"; only the controller | The user wants "held when pressing Crop". The event state covers a Shift pressed while the dialog didn't have focus. `current_event_state` may be deprecated in the installed GTK: **verify**; the controller alone is the fallback |
| Whole-image crop on a pair with an original | Restore the original (`restore_original`) | Write a full-size "cropped" copy | Nothing is left to crop; it also gives users a way back to the original |
| Dangling original (file missing) | Treated as no original | Error | A broken extra file must not block crops; the stored file becomes the new source |
| Wording | Hint: "Hold Shift while cropping to use the cropped image as the original." (held: "You're holding Shift. The cropped image will be used as the original.") | Per-flow wording | One text is true in both flows |

### Files
| Path | New / modified | Responsibility |
|------|----------------|----------------|
| `src/core/library.rs` | modified | `SourceEntry`, `CropBox`, `CropMode`, `NewImage`, manifest v2 read/validate/write, `add_with_sources`, `replace_with_crop`, `restore_original`, `Pair::source_path`/`crop_source_path`, `replace_image` drops a source |
| `src/ui/crop_dialog.rs`, `data/resources/ui/crop-dialog.ui` | modified | Shift tracking, hint label, destructive styling, `cropped` signal gains `destructive: bool` |
| `src/ui/new_pair_dialog.rs` | modified | Slot state `SlotCrop`, `add_cropped` passes originals |
| `src/ui/window.rs` | modified | Open the dialog on the original, `replace_cropped` uses `replace_with_crop`, whole-image restore |
| `AGENTS.md`, `README.md`, `docs/project-plan.md`, specs 17 and 18 (one-line "superseded by S20" notes) | modified | Docs |
| `data/io.github.annarrheim.Duality.metainfo.xml` | modified | Release note only if a release is cut (not part of this step) |

### Interfaces
```rust
// core::library
pub const MANIFEST_VERSION: u32 = 2;            // highest version read and written
pub const MANIFEST_VERSION_MIN: u32 = 1;        // lowest version read

/// The crop box in pixels of the *oriented* original (same space as core::crop::Rect).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CropBox { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl From<crop::Rect> for CropBox { .. }  impl From<CropBox> for crop::Rect { .. }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceEntry { pub file: String, pub crop: CropBox }

pub struct ImageEntry {
    pub file: String,
    pub original_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceEntry>,
}

impl Manifest {
    /// 2 if any image has a source, else 1.
    pub fn required_version(&self) -> u32;
}

impl Pair {
    /// The kept original of `variant`, if the manifest has one *and* the file exists.
    pub fn source_path(&self, variant: Variant) -> Option<PathBuf>;
    /// The file the crop dialog should open: `source_path`, else the stored image.
    pub fn crop_source_path(&self, variant: Variant) -> PathBuf;
    /// The stored crop box when `source_path` is `Some`.
    pub fn crop_box(&self, variant: Variant) -> Option<CropBox>;
}

/// One image handed to `add_with_sources`.
pub struct NewImage<'a> {
    pub path: &'a Path,                       // the file to use as wallpaper (cropped if cropped)
    pub original: Option<(&'a Path, CropBox)>, // the full original to keep, and the box that made `path`
}

pub enum CropMode { KeepOriginal(CropBox), DiscardOriginal }

impl Library {
    pub fn add_with_sources(&self, name: &str, light: NewImage<'_>, dark: NewImage<'_>) -> Result<Pair>;
    pub fn replace_with_crop(&self, id: &str, variant: Variant, cropped: &Path, mode: CropMode) -> Result<Pair>;
    pub fn restore_original(&self, id: &str, variant: Variant) -> Result<Pair>;
}
```
`Library::add` stays and equals `add_with_sources` with no originals. `replace_image` keeps its signature.

Dialog (`CropDialog`):
```rust
// signal "cropped": (x, y, w, h: i32, destructive: bool)
pub fn connect_cropped<F: Fn(&Self, Rect, bool) + 'static>(&self, f: F) -> glib::SignalHandlerId;
```
Slot state in `new_pair_dialog.rs`:
```rust
#[derive(Clone, Copy)] struct SlotCrop { rect: Rect, keep_original: bool }
// light_crop / dark_crop: RefCell<Option<SlotCrop>>
```
Window: `ReplaceSource::Crop { rect: Rect, keep_original: bool }` and `ReplaceSource::Restore`.

### Data model
`manifest.json` v2 (new per-image field, everything else as v1):
```json
"light": { "file": "light-3.jpg", "original_name": "photo.jpg",
           "source": { "file": "light.jpg", "crop": { "x": 120, "y": 0, "w": 1920, "h": 1080 } } }
```
- v1 manifests have no `source`; they load with `source: None`.
- `from_json` rejects (`InvalidManifest`): `version` < 1 or > 2 → `UnsupportedVersion`; `source` present with `version == 1`; `source.file` failing the same name rule as `file`, or equal to `file`, or equal to the other image's `file`/`source.file`; a crop box with `w < 1`, `h < 1`, `x < 0` or `y < 0`.
- `write_manifest` sets `manifest.version = manifest.required_version()` before serializing.
- Rollback: a pair with a source is unreadable by v1.x builds (they show it as broken). To roll back by hand, delete the `source` objects and set `"version": 1`. The cropped files are complete wallpapers, so nothing is lost.

### Key logic
`replace_with_crop(id, variant, cropped, mode)` (all file names inside the pair folder; `tmp`/`rename` as in `replace_image`):
```
pair = get(id); entry = entry(variant)
new_file = first free "<variant>-<n>.<ext of cropped>" (n from 1)
copy cropped -> .tmp-<new_file>; rename -> new_file        // on error: remove tmp, return Io
old_file = entry.file
live_src = entry.source filtered to files that exist       // dangling => None
match mode:
  KeepOriginal(box):
     if live_src is Some(s):  entry.source = {file: s.file, crop: box}; stale = [old_file]
     else:                    entry.source = {file: old_file, crop: box}; stale = []   // old stored image becomes the original
  DiscardOriginal:
     entry.source = None; stale = [old_file] + live_src.file (if any)
entry.file = new_file; entry.original_name = file_name(cropped)
write_manifest; on error: remove new_file, restore nothing else (manifest unchanged), return error
remove stale files (ignore errors)
```
A dangling `source` record (file gone) is dropped in both modes; its file name is never removed.

`restore_original(id, variant)`: if there is no live source → `Ok(pair)` unchanged. Else set `entry.file = source.file`, `entry.original_name = source.file`, `entry.source = None`. Write the manifest, then delete the old cropped file. No new file name is needed: the original's URI differs from the cropped file's, so GNOME reloads.

`add_with_sources`: for each image copy `path` to `<variant>.<ext>`; if `original` is `Some`, also copy it to `<variant>-orig.<ext>` (extension from the original) and set `source` with the given box. Same temp-folder-then-rename as `add`. Version via `required_version()`.

`replace_image`: after the manifest is written, also remove the entry's old source file; `entry.source = None`.

Crop dialog Shift logic:
```
shift_down: Cell<bool>
EventControllerKey (capture) on the dialog: connect_modifiers(|_, state| shift_down = state.contains(CONTROL_MASK))
EventControllerFocus on the dialog: on leave -> shift_down = false (release events are lost without focus)
on shift_down change: hint label text/CSS class ("warning"), Crop button swaps "suggested-action" <-> "destructive-action"
on_crop: destructive = shift_down || current_event_state().contains(CONTROL_MASK); emit cropped(x, y, w, h, destructive)
```
Details pane `crop_selected`: decode `pair.crop_source_path(variant)`; pass `initial = pair.crop_box(variant)` (only when `source_path` is `Some`); size checks use the decoded original. On `cropped(rect, destructive)`:
```
if pair has a live source and rect == whole original  -> ReplaceSource::Restore
else if rect == whole (no source)                     -> nothing to crop (as today)
else                                                  -> ReplaceSource::Crop { rect, keep_original: !destructive }
```
`replace_cropped` bakes from `pair.crop_source_path(variant)` (not the stored file) and calls `replace_with_crop` with `CropMode::KeepOriginal(rect.into())` or `DiscardOriginal`.

New Pair: `apply_crop(slot, .., rect, destructive)` stores `SlotCrop`. `add_cropped` bakes each cropped slot as today; for `keep_original` slots it passes `NewImage { path: baked, original: Some((src, rect.into())) }`, else `NewImage { path: baked, original: None }`; uncropped slots are `NewImage { path: src, original: None }`. The chip keeps "(cropped)". The crop dialog re-opens with the slot's `rect` as `initial` as today.

### Errors and edge cases
| Case | Behaviour |
|------|-----------|
| Pair from v1 (no `source`) | Loads; first plain Crop turns its stored image into the original (no copy needed) |
| Plain Crop twice | Second crop starts from the original with the stored box; the previous cropped file is removed, the original is untouched |
| Original file deleted by hand | `source_path` is `None`; Crop opens the stored image; next Crop drops the dead record (modes above) |
| Shift pressed and released before clicking Crop | Not destructive |
| Dialog loses focus with Shift down (Alt-Tab) | `shift_down` resets on focus leave. Shift held since before the dialog had focus is **not** noticed until it is released and pressed again (no event state is available in gtk4-rs) |
| Keyboard activation (Enter on Crop) with Shift held | Destructive only if the dialog saw the Shift press |
| Crop on a pair whose other image has a source | Other image untouched |
| Whole-image rect, no source | Nothing happens, as in S18 |
| Whole-image rect, source present | `restore_original` (cropped file removed). Shift makes no difference |
| `replace_with_crop` / `restore_original` on unknown id | `NotFound` |
| `cropped` path is not a file | `ImageNotFound`, nothing changed |
| Manifest write fails | New file removed, manifest and old files untouched |
| Disk full while copying | `Io` toast ("Not enough disk space…"); the temporary file is removed |
| Pair is removed or renamed | The folder holds the originals, so both just work. Rename changes only `name` |
| Applied pair re-cropped | Existing S18 re-apply after replace still runs, since the stored file URI changes |
| Opened by an older build (v1.x, v2.0.0) | Pairs with an original show as broken there (unsupported manifest version) but the folder is intact; only affects people mixing builds |

### Security, performance, observability
- **Security:** `source.file` is validated like `file` (no `/`, `\`, leading `.`), so a hand-edited manifest can't make the library delete or read outside the pair folder. Deletes use only names from the validated manifest.
- **Performance budget:** one extra file copy at add time (originals can be tens of MB, copied off the main thread like today). Disk use per cropped image grows by the original's size; `Pair::disk_size` already counts every file in the folder, so the gallery size column stays right. Decoding the original in the crop dialog already runs off the main thread (`Pixels::load`).
- **Logging / metrics:** none (project has none).

### Configuration
None. Shift is fixed; no setting.

### New dependencies
None.

## Test plan
| Test | Level | Covers | Fixtures |
|------|-------|--------|----------|
| `manifest_v1_without_source_loads` | unit | AC5 | v1 JSON |
| `manifest_v2_source_round_trips` | unit | AC1, AC5 | v2 JSON |
| `manifest_v1_with_source_is_invalid` | unit | AC5 | v1 JSON + `source` |
| `manifest_v3_is_unsupported` | unit | AC5 | version 3 |
| `manifest_rejects_bad_source_name_and_box` | unit | AC5 | `../x`, equal names, `w: 0`, `x: -1` |
| `written_version_is_1_without_source_2_with` | unit | AC5 | tempdir library |
| `add_with_sources_keeps_original_and_crop` | unit | AC1 | tempdir, byte files |
| `add_with_sources_without_original_matches_add` | unit | AC1, AC3 | tempdir |
| `replace_with_crop_keep_first_makes_old_file_the_source` | unit | AC2 | tempdir, v1 pair |
| `replace_with_crop_keep_again_removes_previous_crop_keeps_source` | unit | AC2 | tempdir |
| `replace_with_crop_gives_a_new_file_name_each_time` | unit | AC2 | tempdir |
| `replace_with_crop_discard_removes_source_and_old_file` | unit | AC3 | tempdir |
| `replace_with_crop_discard_without_source_acts_like_replace_image` | unit | AC3 | tempdir |
| `replace_with_crop_with_missing_source_drops_the_record` | unit | edge | delete source file by hand |
| `replace_with_crop_missing_cropped_file_changes_nothing` | unit | edge | no such file |
| `restore_original_brings_back_source_and_removes_crop` | unit | AC4 | tempdir |
| `restore_original_without_source_is_a_no_op` | unit | AC4 | tempdir |
| `replace_image_drops_the_source_file` | unit | AC4 | tempdir |
| `crop_source_path_falls_back_to_stored_file` | unit | AC2 | tempdir |
| `remove_deletes_originals` | unit | edge | tempdir |
| `no_temp_files_left_after_each_operation` | unit | AC5 | list the pair dir |
| Plain Crop in New Pair keeps the original (inspect the pair folder) | manual | AC1 | the app |
| Plain Crop on a saved pair, then Crop again: original shown with the box | manual | AC2 | the app |
| Shift held at click: hint turns to a warning while down, button destructive; only the cropped file remains, in both flows | manual | AC3 | the app |
| Release Shift before clicking: not destructive. Alt-Tab with Shift down | manual | AC3 | the app |
| Whole-image crop restores the original | manual | AC4 | an image with the screen's ratio |
| Open a v1 library (existing pairs) | manual | AC5 | the user's library |
| `cargo build`, `fmt --check`, `clippy -D warnings`, `test` | e2e | AC6 | — |

## Tasks
<!-- Tier: haiku | sonnet | opus. "Uses" lists the spec sections an implementer needs. -->
1. [x] **Manifest v2 types and validation** — tier: sonnet — files: `src/core/library.rs` — uses: Interfaces, Data model — done when: `CropBox`, `SourceEntry`, `ImageEntry.source`, `required_version`, version 1–2 reading, the new validation, `write_manifest` setting the version, `Pair::source_path`/`crop_source_path`/`crop_box` exist and the manifest tests pass; existing tests still pass (fix struct literals).
2. [x] **`add_with_sources`** — tier: sonnet — files: `src/core/library.rs` — uses: Interfaces, Key logic — done when: `add` delegates to it and its two tests pass.
3. [x] **`replace_with_crop`, `restore_original`, `replace_image` drops the source** — tier: opus — files: `src/core/library.rs` — uses: Key logic, Errors and edge cases — done when: all `replace_*`, `restore_*`, `crop_source_path_*`, `remove_*` and `no_temp_files_*` tests pass.
4. [x] **Crop dialog: Shift tracking, hint, destructive style, `destructive` in the signal** — tier: sonnet — files: `src/ui/crop_dialog.rs`, `data/resources/ui/crop-dialog.ui` — uses: Design decisions, Key logic — done when: it builds, and by hand the hint and the Crop button react to Shift and the signal carries the flag. Check whether `gtk::current_event_state` is available and not deprecated; else use only the controller.
5. [x] **New Pair: `SlotCrop` and `add_with_sources`** — tier: sonnet — files: `src/ui/new_pair_dialog.rs` — uses: Interfaces, Key logic — done when: plain Crop stores the original, Shift stores only the crop, uncropped slots and Cancel behave as before, no temp files left.
6. [x] **Details pane: open on the original, `replace_with_crop`, restore** — tier: opus — files: `src/ui/window.rs` — uses: Key logic, Errors and edge cases — done when: AC2–AC4 pass by hand, S19's missing handling and the busy/spinner flow are unchanged, a failed crop leaves the pair as it was.
7. [x] **Docs** — tier: haiku — files: `AGENTS.md` (Storage and Wallpaper options rows), `README.md`, `docs/specs/17-*.md`, `docs/specs/18-*.md` (one-line notes), `docs/project-plan.md` — uses: Summary, Design decisions — done when: docs say the crop keeps the original unless Shift is held, with no concrete versions (see README rule).
8. [x] **Checks and hand-check** — tier: sonnet — files: — uses: Test plan — done when: the four cargo checks pass and the manual rows are done (say which were verified by hand).

## Estimate
2–3 person-days (new step; M-sized change touching library, two dialogs and docs). Within the 10-day cap, no split needed.

## Deferred
- Keyboard-only way to choose destructive without Shift-click (e.g. a switch in the dialog) → new step if wanted.
- Version bump and release notes for this change → decided at release time (not part of this step).
- "Restore original" as an explicit button → new step if the whole-image rule isn't enough.
- Re-crop thumbnails/other ratios, zoom, rotate → still out of scope (D11).

## Open questions
- ~~Does the installed GTK deprecate `gtk::current_event_state`?~~ Resolved in T4: gtk4-rs doesn't expose it, so the dialog uses only the key controller's tracked Shift state (reset on focus leave). Keyboard activation with Shift held works only when the dialog saw the Shift press.

## Changelog
- 2026-12-06 — created. User decisions: both flows, Shift held when pressing Crop, manifest v2.
- 2026-12-06 — T4: `current_event_state` is unavailable; Shift is read from the tracked controller state only.
- 2026-12-06 — review: edge-case table corrected for the controller-only Shift detection. Minor, accepted: if the original vanishes between opening the dialog and a whole-image restore, `restore_original` is a no-op and the toast still says updated. To confirm by hand: the hint flips on Shift press and back on release (Wayland modifier state).
- 2026-12-06 — AC5 and AC6 verified (unit tests, four cargo checks). AC1–AC4 and the manual rows need a hand-check on a display.
- 2026-12-06 — hand-check findings: pressing Shift alone must not switch modes. The Crop button no longer restyles; only the hint reacts. A crop is destructive only when Shift is down at the Crop click (the click gesture's modifier state; the tracked state is only the keyboard-activation fallback). Hint wording changed. Supersedes the "destructive Crop button" parts of AC3 and the dialog design.
- 2026-12-06 — the modifier is **Shift**, not Ctrl (hand-check: Ctrl's state reached the dialog only on release on the user's keyboard). The dialog tracks Shift's own key press and release instead of the `modifiers` state. Earlier lines saying Ctrl mean Shift.
- 2026-12-06 — hand-check findings: Shift now works. The Crop button reads "Crop as original" while Shift is held. The details-pane title (`name_label`) has `max-width-chars=24` and its inner label ends in … so a long name can't widen the pane.
- 2026-12-06 — hand-checked by the user: AC1–AC4 and the manual rows pass (with Shift instead of Ctrl). Step done.
