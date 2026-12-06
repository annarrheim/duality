# Duality — plan

_Last updated: 2026-12-06 · Brief: [project-brief.md](project-brief.md)_

## Overview
The biggest platform risk is settled: the Ubuntu background spike (S12) passed. So the plan goes straight into the MVP: apply a light/dark pair (S02), then make it survive deleted originals (S03). After that it builds the usable app (gallery, New Pair dialog, drag and drop), then GNOME Settings integration, and last the shippable v1 (`.deb`, polish). The CLI (S08), `.duality` archives (S09) and the Unsplash roadmap were dropped on 2026-12-04 to keep the app small (D8). One small, time-boxed spike on image formats (S13) runs before image intake is designed in S06. The work is one developer, in sequence. The only real parallelism was S06 next to S07.

## Decisions
| # | Question (from brief) | Decision | Why |
|---|-----------------------|----------|-----|
| D1 | How do plan steps relate to the existing stages 00–11? | Step `Snn` **is** stage `nn`. Specs keep their existing names `docs/specs/NN-<slug>.md`. New steps take S12 and up. | Specs for every stage already exist and are linked from `AGENTS.md`. Renaming them would only add churn. New specs follow the same `NN-<slug>.md` naming. |
| D2 | Where does step status live? | **This plan** is the source of truth for status and project-wide decisions. `docs/spec.md` was removed on 2026-12-03, and its content was folded into `AGENTS.md`, the brief and this plan. | One status table, not two |
| D3 | Website/repository URL (brief §9) | `https://github.com/annarrheim/duality`, confirmed by the user on 2026-12-04 for S10. | It doesn't change the shape of the plan. It only blocks the release. |
| D4 | Distribution beyond `.deb` (brief §9) | No: no PPA or Flathub in v1. **Snap part superseded by D9.** | Already a project decision (`AGENTS.md`) and a brief non-goal |
| D5 | Supported GNOME range (brief §9) | Ubuntu 26.10 / GNOME 51 only. The README says "GNOME 51+". | This is the only environment that is tested |
| D6 | Unsplash key model (brief §9) | Moot: Unsplash integration dropped (D8) | — |
| D7 | Image-format risk (brief §8) | Add **S13**, a spike before S06 (proposed) | It decides which formats `core::images` accepts. Cheap to check, expensive to discover after release. |
| D8 | Scope cut (user decision, 2026-12-04) | Drop the CLI (S08), `.duality` import/export (S09) and the Unsplash roadmap. Remove the Export button (S14). Duality is GUI-only. | Each would add code and attack surface (untrusted archives, network) for features the author doesn't need. A small app has fewer bugs. |
| D9 | Snap distribution (user decision, 2026-12-04) | Add **S15**: a strict snap (`core26` + `gnome` extension, amd64) on the Snap Store and in the release zip, next to the `.deb`. `personal-files` plugs give write access to the real `~/.local/share/duality` and `gnome-background-properties`. Flatpak and PPA stay out. | Reaches users who install from App Center/the store and gets refreshes for free. Using the real-home folders keeps the Settings listing and one library shared with the `.deb`. |
| D10 | Snap library location (user decision, 2026-12-04, after store review) | Inside the snap, the library lives in `$SNAP_USER_COMMON`, and the `wallpaper-library` plug is dropped (**S16**). Only `gnome-background-properties` keeps `personal-files`. This amends D9. | The store reviewer asked for it. The path is stable across refreshes, and Shell can read it. Sharing a library with the `.deb` wasn't needed. |
| D11 | Image crop (user request, 2026-12-05) | Add **S17**: crop each image to the screen's aspect ratio in the New Pair dialog. The library stores only the cropped copy; the manifest doesn't change. This amends the "no image edits" non-goal for this crop only. | Photos rarely match the screen, and GNOME's own fit mode isn't wanted (no `picture-options`). A fixed ratio keeps the UI to one box. |
| D12 | Non-destructive crop (user request, 2026-12-06) | Crop keeps the full original by default (**S20**): the library stores the cropped file GNOME uses plus the original and the crop box. Holding **Shift** when pressing Crop keeps only the cropped image. Applies to the New Pair dialog and saved pairs. Manifest v2 holds the original; a manifest is written as v2 only when an original is kept. This amends S17 and S18's "stored file is the cropped copy only". | Cropping shouldn't lose pixels by accident, and re-cropping should start from the original. Shift keeps the old, space-saving behaviour. |

## Milestones
| Milestone | Outcome | Steps | Estimate |
|-----------|---------|-------|----------|
| Foundation | Repo, empty window, platform risk settled | S00, S01, S12 | 1.7–3.5 d (mostly done) |
| MVP | A chosen pair is applied, follows the style, and survives deleted originals | S02, S03 | 6–11 d |
| M2: usable app | Gallery, New Pair dialog and details pane, drag and drop onto the New Pair slots | S13, S04, S05, S06 | 10.5–18 d |
| M3: platform citizen | Pairs listed in GNOME Settings | S07 (S08 dropped) | 2–3 d |
| M4: shippable | Scope cut, `.deb`, polish and README | S14, S10, S11 (S09 dropped) | 6–11 d |
| M5: Snap Store | Duality installs as a snap from the store | S15, S16 | 2.5–5 d |
| M6: crop | Images can be cropped to the screen's ratio, before a pair is added and on saved pairs | S17, S18, S19, S20 | 6.5–11 d |

## Dependency graph
```mermaid
graph LR
  S00 --> S01 --> S02 --> S03 --> S04 --> S05
  S12 -.-> S02
  S05 --> S06
  S13 --> S06
  S05 --> S07
  S03 --> S07
  S07 --> S14
  S06 --> S14
  S14 --> S10 --> S11
  S11 --> S15 --> S16
  S06 --> S17
  S16 --> S17 --> S18 --> S19 --> S20
```
Can run in parallel: S13 ∥ anything before S06. S06 ∥ S07. (S08 and S09 were dropped, D8.)

## Steps

### S00 — Repository setup
- **Kind:** foundation · **Milestone:** Foundation · **Status:** done · **Spec:** [00-repository-setup.md](specs/00-repository-setup.md)
- **Goal:** In a fresh git repository, `cargo build`, `fmt`, `clippy` and `test` all pass.
- **Scope:**
  - In: Cargo package, lib and bin targets, LICENSE, README skeleton, toolchain pin
  - Out: CI, any GTK code
- **Depends on:** —
- **Brief refs:** §2 constraints
- **Deliverables:** `Cargo.toml`, `src/lib.rs`, `src/main.rs`, `LICENSE`, `README.md`, `rust-toolchain.toml`
- **Acceptance criteria:**
  - [x] The four checks pass, and the initial commit exists
- **Estimate:** XS · 0.5–1 d

### S01 — Hello GTK
- **Kind:** foundation · **Milestone:** Foundation · **Status:** done · **Spec:** [01-hello-gtk.md](specs/01-hello-gtk.md)
- **Goal:** `cargo run` opens an empty libadwaita Duality window that follows the system style.
- **Scope:**
  - In: `adw::Application`, `DualityWindow` template in a GResource, primary menu (About, Quit), Ctrl+Q and Ctrl+W, empty state
  - Out: wallpaper logic, `.desktop` file and icons (S10)
- **Depends on:** S00
- **Brief refs:** §6 "Native GNOME UI toolkit"
- **Deliverables:** `build.rs`, `data/resources/`, `src/ui/{mod,window}.rs`
- **Acceptance criteria:**
  - [x] fmt, clippy and test pass
  - [x] Checked by hand: header bar, menu and empty state shown. Switches to dark and back live. About and Quit work.
- **Estimate:** S · 1–2 d (code is committed; only the manual check is left)

### S12 — Spike: Ubuntu background handling
- **Kind:** spike · **Milestone:** Foundation · **Status:** done · **Spec:** — (recorded in the brief, §2 Assumptions and §8)
- **Goal:** Find out whether Ubuntu 26.10 honors `picture-uri-dark` and user-folder background-properties XML.
- **Scope:**
  - In: hand-written `duality-test.xml`, `gsettings` toggles
  - Out: any code
- **Depends on:** —
- **Brief refs:** risk "Ubuntu's patched GNOME"
- **Deliverables:** a recorded decision: the platform mechanism works
- **Acceptance criteria:**
  - [x] The pair appears in Settings › Appearance after reopening it (no logout), can be selected, and follows the style
- **Estimate:** XS · 0.2–0.5 d

### S02 — Wallpaper setter
- **Kind:** feature · **Milestone:** MVP · **Status:** done · **Spec:** [02-wallpaper-setter.md](specs/02-wallpaper-setter.md)
- **Goal:** Pick a light and a dark image, click Apply, and the wallpaper follows the system style.
- **Scope:**
  - In: `WallpaperBackend` trait, `GSettingsBackend` and `MemoryBackend`, two slots with file dialogs, Apply, toasts
  - Out: copying files (S03), saving or naming pairs
- **Depends on:** S01 (S12 de-risked it)
- **Brief refs:** §2 feature 2; §6 "Settings store access"
- **Deliverables:** `src/core/wallpaper.rs` with unit tests, slot UI in the window
- **Acceptance criteria:**
  - [x] Apply changes the wallpaper, and `picture-uri-dark` holds the dark URI
  - [x] Toggling the style swaps the image. Paths with spaces or accents work.
  - [x] `cargo test` touches no real GSettings
- **Estimate:** S · 2–4 d

### S03 — Pair storage
- **Kind:** feature · **Milestone:** MVP · **Status:** done · **Spec:** [03-pair-storage.md](specs/03-pair-storage.md)
- **Goal:** An applied selection is saved as a pair of copied images, so deleting the originals doesn't break the wallpaper.
- **Scope:**
  - In: `Pair`, versioned `Manifest`, `Library` (open, list, get, add, remove, apply, applied), atomic writes
  - Out: gallery UI (S04), Settings XML (S07)
- **Depends on:** S02
- **Brief refs:** §2 feature 3; §6 "Pair storage (library)"
- **Deliverables:** `src/core/library.rs` with tests on a `TempDir`. The GUI calls `add` then `apply`.
- **Acceptance criteria:**
  - [x] Deleting the original files leaves the wallpaper working
  - [x] A simulated crash mid-add leaves no partial pair folder
- **Estimate:** M · 4–7 d

### S13 — Spike: wallpaper image formats
- **Kind:** spike · **Milestone:** M2 · **Status:** done · **Spec:** —
- **Goal:** Decide which image formats and sizes `core::images` accepts, based on what GNOME Shell 51 on Ubuntu 26.10 actually draws as a background.
- **Scope:**
  - In: try JPEG, PNG, WebP, AVIF, HEIC, JXL, SVG, TIFF, and an 8K+ image, by setting them with `gsettings` and previewing them in GTK. Note time-to-draw and memory for the large one.
  - Out: production code, image conversion
- **Depends on:** — (must finish before S06)
- **Brief refs:** risk "Image formats GTK can preview but Shell can't draw"; §6 "Image decoding and previews"
- **Deliverables:** a format table and a size limit, recorded under Decisions in `06-drag-and-drop.md` (where `core::images` is introduced), plus a line in the brief
- **Acceptance criteria:**
  - [x] Every tested format is marked as working in Shell, previewing in GTK, or both
  - [x] The allowed list and the maximum dimensions/size are written down
- **Estimate:** XS · 0.5–1 d

### S04 — Library gallery
- **Kind:** feature · **Milestone:** M2 · **Status:** done · **Spec:** [04-library-gallery.md](specs/04-library-gallery.md)
- **Goal:** Saved pairs appear in a grid that survives restarts, and each can be applied or deleted.
- **Scope:**
  - In: `PairObject` and `ListStore`, a `GridView` with split thumbnails, an Applied badge kept in sync with outside changes, a simple side pane, delete confirmation, the empty state, and the New Pair button opening a plain dialog
  - Out: the polished dialog and details pane (S05), drag and drop (S06)
- **Depends on:** S03
- **Brief refs:** §2 feature 3
- **Deliverables:** gallery widgets and templates
- **Acceptance criteria:**
  - [x] 3 pairs persist across a restart, and the badge follows Apply and outside changes
  - [x] Delete removes the pair from disk and from the grid
  - [x] Scrolling stays smooth with 50 pairs (thumbnails load asynchronously)
- **Estimate:** M · 4–7 d

### S05 — New Pair dialog and details pane
- **Kind:** feature · **Milestone:** M2 · **Status:** done · **Spec:** [05-new-pair-and-details.md](specs/05-new-pair-and-details.md)
- **Goal:** The UI flows from the mockups work: create, rename, replace images, and apply from the details pane.
- **Scope:**
  - In: `adw::Dialog` New Pair with name, slots and switches. A details pane with mini-desktop previews, rename, replace image, Apply/Export/Delete, and a breakpoint at 360 px.
  - Out: drag and drop (S06), image editing, working Export (S09)
- **Depends on:** S04
- **Brief refs:** §2 feature 1
- **Deliverables:** dialog and details templates, plus `Library` rename/replace with tests
- **Acceptance criteria:**
  - [x] "Apply after adding" off adds the pair without applying it
  - [x] A rename survives a restart. Replacing the dark image of the applied pair shows the new image at once in dark mode.
  - [x] Minimum window size 720×500 with gallery and pane side by side (changed from "usable at 360 px")
- **Estimate:** M · 5–8 d

### S06 — Drag and drop
- **Kind:** feature · **Milestone:** M2 · **Status:** done · **Spec:** [06-drag-and-drop.md](specs/06-drag-and-drop.md)
- **Goal:** Images dragged from Files can be dropped onto the New Pair dialog's Light and Dark slots.
- **Scope:**
  - In: one drop target per New Pair slot (one image each), hover styling, and `core::images` as the single intake point using S13's rules
  - Out: drops on the gallery, the empty state, the details previews or elsewhere in the dialog; multi-image drops and Swap (user decision, 2026-12-03); dragging pairs out; remote URLs
- **Depends on:** S05, S13
- **Brief refs:** §2 feature 1; risk "Image formats…"
- **Deliverables:** `src/core/images.rs` with tests, `ui::dnd`, and drop targets on both slots
- **Acceptance criteria:**
  - [x] Dropping one image on a slot fills it, with the hover highlight, as **Choose…** would
  - [x] A `.txt` file, two files or a non-local file is rejected with a toast
  - [x] Formats outside S13's list are rejected with a clear message
- **Estimate:** S · 1–2 d

### S07 — GNOME Settings integration
- **Kind:** feature · **Milestone:** M3 · **Status:** done · **Spec:** [07-gnome-settings-integration.md](specs/07-gnome-settings-integration.md)
- **Goal:** Pairs with "Show in GNOME Settings" on appear in and work from Settings › Appearance.
- **Scope:**
  - In: `gnome_props` XML renderer, `sync_gnome_properties()` run at startup and after every change, touching only `duality-*` files
  - Out: system folders
- **Depends on:** S03, S05
- **Brief refs:** §2 feature 4; §6 "Background-properties XML"; S12's result
- **Deliverables:** `src/core/gnome_props.rs` with snapshot, escaping and orphan tests
- **Acceptance criteria:**
  - [x] Toggling, deleting and restarting keep the Settings list correct, as the spec describes
  - [x] Files without the `duality-` prefix are never touched (tested)
- **Estimate:** S · 2–3 d

### S08 — Command line
- **Kind:** feature · **Milestone:** M3 · **Status:** dropped (D8, 2026-12-04) · **Spec:** [08-cli.md](specs/08-cli.md)
- **Goal:** `duality list/apply/add/remove/current` manage the same library from a terminal.
- **Scope:**
  - In: clap subcommands, exit codes 0/1/2, `--json`, confirmation on a TTY, completion generation
  - Out: import/export (S09), any daemon
- **Depends on:** S03, S07
- **Brief refs:** §2 feature 5; §6 "CLI parsing"
- **Deliverables:** `src/cli.rs`, dispatch in `main.rs`, `assert_cmd` tests with a temporary `XDG_DATA_HOME`
- **Acceptance criteria:**
  - [ ] The spec's add/list/remove/apply scenarios pass, and `list --json` parses
  - [ ] The GUI reflects CLI changes within about a second
- **Estimate:** S · 2–4 d

### S09 — Import/export
- **Kind:** feature · **Milestone:** M4 · **Status:** dropped (D8, 2026-12-04) · **Spec:** [09-import-export.md](specs/09-import-export.md)
- **Goal:** A pair round-trips through a `.duality` zip, from both the GUI and the CLI.
- **Scope:**
  - In: `core::archive` (zip, stored uncompressed), validation (traversal via `enclosed_name()`, allowlisted entries, 200 MB cap, manifest version), handling of ID and name collisions, GUI and CLI entry points
  - Out: bundles of several pairs, HEIC containers (decided in spec 09)
- **Depends on:** S05, S08
- **Brief refs:** §2 feature 6; §6 "Archive read/write"; risk "malicious `.duality`"
- **Deliverables:** `src/core/archive.rs` with tests on crafted archives, Export/Import actions, CLI subcommands
- **Acceptance criteria:**
  - [ ] Export, delete and import give an identical pair. Importing twice gives "Alpine (2)".
  - [ ] A crafted `../evil` archive or an oversize archive is rejected and writes nothing
- **Estimate:** M · 4–6 d

### S14 — Scope cut
- **Kind:** hardening · **Milestone:** M4 · **Status:** done · **Spec:** [14-scope-cut.md](specs/14-scope-cut.md)
- **Goal:** The app and the docs match the GUI-only scope of D8.
- **Scope:**
  - In: remove the details pane's disabled **Export** button; update the docs (plan, brief, `AGENTS.md`, specs 10 and 11) for D8; delete the Unsplash roadmap spec
  - Out: any other UI change
- **Depends on:** S05, S07
- **Brief refs:** D8
- **Deliverables:** `data/resources/ui/window.ui` without Export; updated docs
- **Acceptance criteria:**
  - [x] The details pane shows only Apply and Delete
  - [x] No doc still plans a CLI, `.duality` archives or Unsplash
- **Estimate:** XS · < 0.5 d

### S10 — Packaging
- **Kind:** release · **Milestone:** M4 · **Status:** done · **Spec:** [10-packaging.md](specs/10-packaging.md)
- **Goal:** `cargo deb` produces a `.deb` that installs and launches from the app grid.
- **Scope:**
  - In: `.desktop` file, AppStream metainfo, icons, `[package.metadata.deb]`, `HANDLES_OPEN` for images
  - Out (D8): the `.duality` MIME type, shell completions
  - Out: PPA, Flatpak, Snap
- **Depends on:** S01–S07, S13, S14
- **Brief refs:** §6 "Packaging"; §2 success criteria
- **Deliverables:** files under `data/`, `scripts/build-deb.sh`, a `.deb`
- **Acceptance criteria:**
  - [x] lintian shows no errors. `desktop-file-validate` and `appstreamcli validate` pass.
  - [x] It installs and launches with its icon. `apt remove` cleans up everything outside `$HOME`.
  - [x] The website URL is confirmed (D3) before the metainfo ships
- **Estimate:** S · 2–4 d

### S11 — Polish and README
- **Kind:** hardening · **Milestone:** M4 · **Status:** done · **Spec:** [11-polish-and-readme.md](specs/11-polish-and-readme.md)
- **Goal:** v1.0: undo, search, shortcuts, robust errors, and a README you can follow with real screenshots.
- **Scope:**
  - In: undo for Apply and Delete, search, accelerators, remembered window state (GSettings schema), handling of missing or corrupt pairs, disk-full and permission messages, the final README and screenshots
  - Out: new features, translations
- **Depends on:** S10
- **Brief refs:** §2 success criteria
- **Deliverables:** UI changes, the app's GSettings schema, `README.md`, `docs/screenshots/*.png`
- **Acceptance criteria:**
  - [x] Undo restores the exact previous wallpaper, including a stock one. Undo after Delete keeps the pair.
  - [ ] A fresh Ubuntu 26.10 VM installs Duality using only the README (deferred, see spec 11)
- **Estimate:** M · 4–7 d

### S15 — Snap package
- **Kind:** release · **Milestone:** M5 · **Status:** done · **Spec:** [15-snap-package.md](specs/15-snap-package.md)
- **Goal:** `scripts/build-snap.sh` produces a strictly confined snap that works like the `.deb`, and it is published to the Snap Store (edge first).
- **Scope:**
  - In: `snap/snapcraft.yaml` (`core26`, `gnome` extension, amd64), `personal-files` plugs for the real `~/.local/share/duality` and `gnome-background-properties`, finding the real home inside the snap, a `snap connect` hint when access is missing, the `.snap` in the release zip, README, store registration and the auto-connect request
  - Out: arm64, `removable-media`, Flatpak, PPA, promoting to `stable` (waits on store review)
- **Depends on:** S10, S11
- **Brief refs:** §6 "Packaging"
- **Deliverables:** `snap/snapcraft.yaml`, `scripts/build-snap.sh`, `src/ui/paths.rs`, an updated `scripts/release.sh` and README, a `.snap` on the `edge` channel
- **Acceptance criteria:**
  - [x] The snap builds; `snapcraft` shows no errors, and `snap-review` shows only the store-declaration errors (spec 15, AC1)
  - [x] Once installed and connected, it launches from the app grid with its icon, applies pairs from the real `~/.local/share/duality`, lists them in GNOME Settings and shares the library with the `.deb`
  - [x] Without the plugs connected, it shows the `snap connect` commands
  - [x] A refresh keeps the wallpaper. Removing the snap leaves the user's data.
  - [ ] It is on the store's `edge` channel and the auto-connect request is filed (the request is [filed](https://forum.snapcraft.io/t/personal-files-and-d-bus-request-for-duality/54794); revision 1 is held for store review before it reaches `edge`)
- **Estimate:** S · 2–4 d

### S16 — Snap library in SNAP_USER_COMMON
- **Kind:** release · **Milestone:** M5 · **Status:** done · **Spec:** [16-snap-user-common-library.md](specs/16-snap-user-common-library.md)
- **Goal:** Follow the store review: inside the snap, keep the library in `$SNAP_USER_COMMON` and drop the `wallpaper-library` plug.
- **Scope:**
  - In: `paths::library_root()` in a snap, narrowing the alert to the Settings folder, `snapcraft.yaml`, the README, a new upload and the forum reply
  - Out: migrating data from `~/.local/share/duality`, the Wallpaper portal
- **Depends on:** S15
- **Brief refs:** §6 "Packaging"
- **Deliverables:** code and README changes, a new `.snap` revision on the store
- **Acceptance criteria:**
  - [x] In the snap, pairs and the applied wallpaper live under `~/snap/duality/common`; the `.deb` is unchanged
  - [x] `snap-review` flags only `gnome-background-properties` and `dbus-duality`
  - [x] The Settings listing, refresh and the narrowed alert work
- **Estimate:** XS · 0.5–1 d

### S17 — Crop images in the New Pair dialog
- **Kind:** feature · **Milestone:** M6 · **Status:** done · **Spec:** [17-crop-in-new-pair.md](specs/17-crop-in-new-pair.md)
- **Goal:** Each slot of the New Pair dialog has a **Crop…** button that crops its image to the screen's aspect ratio; the stored file is the cropped copy.
- **Scope:**
  - In: `core::crop` (geometry, pixel crop, file output), a crop dialog with a draggable and resizable box locked to the ratio, the crop preview in the slot, README and AGENTS.md updates
  - Out: cropping from the details pane, other ratios or free-form crop, zoom, rotate and other edits, per-monitor crops
- **Depends on:** S06, S16
- **Brief refs:** §6 "Non-goals"
- **Deliverables:** `src/core/crop.rs`, `src/ui/crop_area.rs`, `src/ui/crop_dialog.rs`, `data/resources/ui/crop-dialog.ui`, changes to the New Pair dialog and docs
- **Acceptance criteria:**
  - [ ] Crop… opens a box of the screen's ratio, which moves and resizes without leaving the image or changing ratio (geometry is unit-tested; the pointer behaviour wasn't reported checked by hand)
  - [x] The slot previews the crop, and the stored file has exactly the cropped size. The original is untouched.
  - [ ] Cancel, a new image and an uncropped add behave as before, and no temporary files are left
  - [x] Build, fmt, clippy and test pass
- **Estimate:** M · 3–5 d
- **Release:** ships as v2.0.0 (user decision, 2026-12-05)

### S18 — Crop existing pairs
- **Kind:** feature · **Milestone:** M6 · **Status:** done · **Spec:** [18-crop-existing-pairs.md](specs/18-crop-existing-pairs.md)
- **Goal:** The details pane's replace rows get a crop icon button that crops a saved pair's light or dark image and replaces it with the cropped copy.
- **Scope:**
  - In: a crop button before the replace icon in each row, reuse of the S17 crop dialog and `Library::replace_image`, keeping the image's original name, a re-apply when the pair is applied, README
  - Out: keeping the original or Undo, other ratios, zoom and rotate
- **Depends on:** S17
- **Brief refs:** §6 "Non-goals"
- **Deliverables:** `src/ui/crop_support.rs`, changes to `core::crop`, the details pane and the README
- **Acceptance criteria:**
  - [ ] The button opens the crop dialog on the stored image, and Cancel changes nothing
  - [ ] Crop replaces the image, re-applies an applied pair and refreshes thumbnails, with the other image untouched
  - [x] The original name is kept, no temporary files are left, and the four cargo checks pass
- **Estimate:** S · 1–2 d

### S19 — Missing images in the details pane
- **Kind:** hardening · **Milestone:** M6 · **Status:** done · **Spec:** [19-missing-image-handling.md](specs/19-missing-image-handling.md)
- **Goal:** The details pane says exactly which image file is missing, shows a pleasant placeholder preview, and disables Crop for it. The gallery's "Images missing" box gets padding.
- **Scope:**
  - In: per-image missing detection, warning icons before the crop buttons, a placeholder preview, the card padding, README
  - Out: live folder watching, a Remove action in the pane
- **Depends on:** S18
- **Brief refs:** —
- **Deliverables:** changes to `thumbnail.rs`, `mini_desktop.rs`, `window.rs`, the `.ui` files and the CSS
- **Acceptance criteria:**
  - [ ] Only the missing image's row shows a warning icon, and its crop button is disabled; Replace still works and clears it
  - [ ] A missing image's preview is a placeholder inside the fake desktop; the other preview is real
  - [x] The four cargo checks pass; the card padding is applied (GUI parts of S19 not yet checked by hand)
- **Estimate:** XS · 0.5–1 d

### S20 — Non-destructive crop
- **Kind:** feature · **Milestone:** M6 · **Status:** done · **Spec:** [20-non-destructive-crop.md](specs/20-non-destructive-crop.md)
- **Goal:** Crop keeps the original and the crop box by default, so a saved pair can be re-cropped from the original. Holding Shift when pressing Crop discards the original (the S17/S18 behaviour).
- **Scope:**
  - In: manifest v2 (`source` per image), `Library::add_with_sources`, `replace_with_crop`, `restore_original`, Shift handling and a hint in the crop dialog, both crop flows, docs
  - Out: a keyboard-only destructive switch, an explicit Restore button, other ratios, zoom and rotate
- **Depends on:** S19
- **Brief refs:** §6 "Non-goals"
- **Deliverables:** changes to `core::library`, `crop_dialog.rs`, `crop-dialog.ui`, `new_pair_dialog.rs`, `window.rs`, `AGENTS.md`, README
- **Acceptance criteria:**
  - [x] Plain Crop in New Pair stores the cropped image and the original; the cropped copy is what GNOME uses
  - [x] Plain Crop on a saved pair keeps the original; Crop again opens the original with the previous box
  - [x] Shift held when pressing Crop keeps only the cropped image, in both flows, with a warning hint while Shift is down
  - [x] A whole-image crop restores the original; Replace drops the old original
  - [x] Manifest v1 pairs load unchanged, and no temporary files are left (unit-tested)
  - [x] The four cargo checks pass
- **Estimate:** S–M · 2–3 d

## Estimate summary
- **Total:** 32–57 person-days (was 33–59 before S06 was narrowed), of which about 2–3 are already done (S00, most of S01, S12). The brief's core estimate is 30–53 days plus 1–2 already done. The plan is about 10% higher because of the image-format spike (S13) and because the per-stage numbers include their own testing time.
- **Critical path:** S00 → S01 → S02 → S03 → S04 → S05 → S07 → S14 → S10 → S11. As a solo project this is almost the whole plan.
- **After the D8 cut (2026-12-04):** S08 (2–4 d) and S09 (4–6 d) are dropped, so the total falls to about 26–47 person-days. S00–S07, S12, S13 and S14 are done; S10 (2–4 d) and S11 (4–7 d) remain.

## Not planned
- Unsplash search and download: dropped (D8); the roadmap spec was deleted
- Command line and `.duality` import/export: dropped (D8; specs 08 and 09 kept for the record)
- Importing macOS `.heic` light/dark wallpapers: decided against (spec 09, before it was dropped)
- Fit modes, lock screen and image editing other than the S17 crop (D11): v1 non-goals
- CI: none for now (project decision). Checks run locally in every step's acceptance criteria.
- Translations: out of scope in S11
- Flatpak and PPA distribution (D4). Snap is planned as S15 (D9).

## Changelog
- 2026-12-03: created from the brief dated 2026-12-03. Stages 00–11 mapped to S00–S11; spike S12 recorded as done; spike S13 added.
- 2026-12-03: became the source of truth for status; `docs/spec.md` removed (D2).
- 2026-12-03: S01 done (window checks passed by hand).
- 2026-12-03: S02 done. Apply, `picture-uri-dark`, style switching and accented paths were checked by hand. Review fixes and a fix for the slot sizes found by hand are recorded in spec 02.
- 2026-12-03: S03 done. Copies, on-disk layout and the wallpaper surviving deleted originals were checked by hand. Review fixes are recorded in spec 03.
- 2026-12-03: S04 done. Restart, badge, delete and 50-pair scrolling were checked by hand. Review fixes and visual polish found by hand are recorded in spec 04. Naming and renaming stay in S05.
- 2026-12-03: S05 done. Checked by hand. Changed by user decision: a 720×500 minimum window size replaces the narrow-window overlay. Review fixes are recorded in spec 05.

- 2026-12-03: S06 narrowed to drag and drop onto the New Pair slots only (user decision). Estimate lowered from 2–4 to 1–2 days.
- 2026-12-04: S13 done. Shell draws every tested format except AVIF. Limits: 16384 px per side and 200 MB per file. Recorded in the spec 06 Decisions and in the brief.
- 2026-12-04: S06 done. Drops onto the New Pair slots were checked by hand from Files, including the rejections. Review fixes are recorded in spec 06: sniffing by content, and the dialog's own toasts.
- 2026-12-04: S07 done. Checked by hand on GNOME 51: the Settings listing, picking the pair from Settings, toggling, deleting and restarting. Review fixes are recorded in spec 07.
- 2026-12-04: scope cut D8 (user decision): S08 (CLI) and S09 (import/export) dropped, and the Unsplash roadmap removed. S14 added and done: the Export button is removed and the docs updated. S10 now depends on S01–S07, S13 and S14, without the `.duality` MIME type or completions.
- 2026-12-04: S10 done. Checked by hand: installing the `.deb`, the app-grid icon and launch, Open With from Files, and `apt remove`. lintian shows no errors and 2 accepted warnings. The review fixes are recorded in spec 10.
- 2026-12-04: S11 done; v1.0.0 tagged. Undo, search, shortcuts, window state, the missing-image card and the README were checked by hand. The fresh-VM install check is deferred. Review fixes and the replace-thumbnail bug fix are recorded in spec 11.
- 2026-12-04: fix after S11: debug builds now find the window-state schema through `env!("OUT_DIR")` instead of a path cached by `build.rs`, which went stale when the repository folder was moved.
- 2026-12-04: fix after S10: `Cargo.toml` gains `homepage` and `repository`, so the `.deb` control fields have a `Homepage`, which App Center shows as the developer website.
- 2026-12-04: D9 (user decision): Snap distribution added as S15 (milestone M5) and specced. It supersedes the snap part of D4. AGENTS.md and the brief now allow a snap.
- 2026-12-04: S15 done. The snap builds on core26 and was checked by hand on Ubuntu 26.10: install, connect, the missing-access alert, apply, the Settings listing, a library shared with the `.deb`, refresh and remove. Found by hand: the app needs a session-bus `dbus` slot for its app ID. Revision 1 is uploaded and held for store review. Deferred: the forum auto-connect request and checking the release zip at the next release.
- 2026-12-04: S15 store request filed on the Snapcraft forum. Only the store's review of revision 1 is left before the release to `edge`.
- 2026-12-04: v1.1.0 tagged (local). The release zip holds the `.snap`, so S15's AC10 is checked.
- 2026-12-04: the store reviewer suggested `$SNAP_USER_COMMON` for the snap's library and asked about the Wallpaper portal; the dbus slot was approved. D10 (user decision): S16 added and specced. It moves the snap library and keeps `gnome-background-properties`.
- 2026-12-04: S16 done. The snap library is in `$SNAP_USER_COMMON` and only `gnome-background-properties` needs `personal-files`. Checked by hand, then released as v1.1.1, store revision 2. The store review is still pending.
- 2026-12-05: D11 (user request): S17 added and specced. New Pair slots get a crop to the screen's aspect ratio, stored as a cropped copy. AGENTS.md's "Wallpaper options" row is amended in the step's first task.
- 2026-12-05: S17 will be released as v2.0.0, a major version (user decision).
- 2026-12-05: S18 added and specced (user request): crop saved pairs from the details pane. It was deferred from S17. Proposed: ship S17 and S18 together as v2.0.0, so S17's version bump waits for S18.
- 2026-12-05: S17 and S18 done and released together as v2.0.0 (version bumped). The user checked the snap build by hand: cropping works and images load from other drives. The pointer, Cancel and details-pane criteria were not reported checked and are left unticked in the plan and specs. Review fixes, the S17 spinner and the S18 icon (`edit-cut-symbolic`, no crop icon in Adwaita) are recorded in the specs.
- 2026-12-05: S19 added and specced from the user's hand-check findings on S18 (missing-image handling). It supersedes S18's AC5 wording, and ships in v2.0.0 as well.
- 2026-12-05: S19 done; hand-checked by the user together with the S17 and S18 GUI criteria (all passed).
- 2026-12-06: D12 (user request): S20 added and specced. Crop becomes non-destructive by default (original + crop box kept, manifest v2); Shift when pressing Crop discards the original. It amends S17 and S18.
- 2026-12-06: S20 implemented (T1–T7) and reviewed; the core criteria and the cargo checks pass. It stays `in-progress` until the user hand-checks the GUI criteria (crop keeps the original, Shift discards it, re-crop, restore).
- 2026-12-06: S20 done. Hand-checked by the user. Changed by hand-check: the modifier is Shift (not Ctrl), the Crop button reads "Crop as original" while it is held, and long pair names are ellipsized in the details pane. Not released yet; the version bump is deferred.
