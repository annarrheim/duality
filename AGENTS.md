# AGENTS.md

Guidance for AI coding agents working on **Duality**. Read this first, then the plan entry and the spec for the step you're working on.

## What this is
Duality is a GTK4/libadwaita desktop app for **Ubuntu 26.10 / GNOME Shell 51**. Users pick images from disk and save them as **light/dark wallpaper pairs**. A pair follows the system style: Duality sets `org.gnome.desktop.background` `picture-uri` (light) and `picture-uri-dark` (dark), and GNOME Shell switches between them by itself. There is **no daemon**.

- App ID: `io.github.annarrheim.Duality`, binary: `duality`
- License: GPL-3.0-or-later
- Maintainer: Anler Hernández Peral <anler86+git@gmail.com>

## Where things are
- `docs/project-brief.md`: the why. Goal, prior art, glossary, dependency estimates, risks and open questions.
- `docs/project-plan.md`: the what and when. Ordered steps `S00`, `S01`, … with dependencies, acceptance criteria, estimates and **status**, plus the project-wide **Decisions** table. **This is the source of truth for progress.**
- `docs/specs/NN-<slug>.md`: the how. One implementation spec per step: step `SNN` ↔ `docs/specs/NN-<slug>.md` (e.g. S02 ↔ `02-wallpaper-setter.md`). Older specs say "stage NN", which means step `SNN`. Each spec has Goal, Depends on, Scope/Out of scope, Design notes, Tasks, Acceptance criteria and Decisions/Open questions. New specs use the same naming and sections.
- `docs/screenshots/`: real screenshots of the app (`library-light.png`, `new-pair-add.png`), used by the README and the AppStream metainfo. Retake them by hand (Alt+Print) when the UI changes.

Pipeline: brief → plan → spec → code. When the brief changes, update the plan. When a step is about to start and has no spec, write its spec first.

## How to work: step by step
1. Work on **one step at a time**. Pick the next step from `docs/project-plan.md`: its **Depends on** steps must all be `done` there. Follow the dependency graph, not the numbers (e.g. S13 comes before S06).
2. A step without a spec gets one first (`docs/specs/NN-<slug>.md`). Then set its plan status to `specced`. Spike steps may skip the spec, because their deliverable is a recorded decision.
3. When you start a step, set its status to `in-progress` in the plan.
4. Stay within the spec's **Scope**. Anything listed under **Out of scope** belongs to a later step, so don't pull it in early.
5. Tick the spec's task checkboxes as you go.
6. A step is **done** only when every acceptance criterion in its spec and in its plan entry passes. Then tick the plan entry's criteria and set its status to `done`. Never rewrite a `done` step; record corrections as a new step.
7. If you hit a decision the spec doesn't cover, ask the user and record the answer in that spec's **Decisions** section. Record project-wide decisions in the plan's **Decisions** table too, and below under *Decisions to respect* if agents must follow them.
8. Don't add features or steps that aren't in the plan. Propose them instead. New steps take the next free ID; never renumber.

## Decisions to respect
| Topic | Decision |
|---|---|
| Stack | Rust stable, `gtk4` (as `gtk`), `libadwaita` (as `adw`), Cargo |
| Binary | A single `duality` that opens the GUI. There is no CLI (dropped, plan D8). |
| UI definitions | GTK `.ui` XML composite templates in a GResource compiled by `build.rs` (`glib-build-tools`). **No Blueprint.** |
| Storage | Images are **copied** to `~/.local/share/duality/pairs/<pair-id>/{manifest.json, light.<ext>, dark.<ext>}` (in the snap: `$SNAP_USER_COMMON/pairs/<pair-id>/`, plan D10). Writes are atomic: build in a temporary folder, then rename. The manifest has a `version` field. When an image is cropped, the original is kept next to the cropped copy as `<variant>-orig.<ext>` (or the pre-crop file), and the manifest is version 2 with a `source` field for the crop box (S20, plan D12). |
| GNOME Settings | Write `~/.local/share/gnome-background-properties/duality-<pair-id>.xml`. **Only ever touch files with the `duality-` prefix.** |
| Wallpaper options | None in v1: no fit mode or lock screen. The only image edit is the crop to the screen's ratio, in the New Pair dialog and on saved pairs (plan D11, S17, S18); a crop keeps the original unless Shift is held (plan D12, S20). Don't touch `picture-options`. |
| Gallery order | Newest first |
| New-pair defaults | "Apply after adding" on, "Show in GNOME Settings" on |
| Packaging | `.deb` via cargo-deb, and a strict snap via snapcraft (plan D9, S15). No Flatpak. |
| CI | None for now; checks run locally |
| Scope | GUI-only (plan D8): no CLI, no `.duality` archives, no Unsplash or other online sources. Don't add them back without a plan change. Image intake stays in one place (`core::images`); the crop (`core::crop`) is the one allowed image edit, and it keeps the original (plan D12, S20). |

## Architecture rules
```
src/main.rs      entry point: starts the GUI
src/lib.rs       core: no GTK widgets (gio/glib allowed)
src/core/        wallpaper.rs, library.rs, images.rs, gnome_props.rs
src/ui/          gtk4 + libadwaita widgets
data/            resources (.ui, css), .desktop, metainfo, icons, mime
```
- **`core` never depends on GTK widgets.** The GUI is a thin layer over `core::Library`.
- GSettings access goes through the `WallpaperBackend` trait: `GSettingsBackend` for real use, `MemoryBackend` for tests.
- `Library::open(root)` takes its root folder as a parameter. Never hard-code `~/.local/share` inside core logic.
- Decode images off the main thread (`gio::spawn_blocking`). Don't block the GTK main loop.
- Errors are shown to the user as toasts. **No panics** on user or I/O errors (`thiserror` in core).

## Commands
```sh
cargo build
cargo run                       # GUI
cargo fmt --check
cargo clippy -- -D warnings
cargo test
```
All four checks (build, fmt, clippy, test) must pass before a step is done.

Useful for manual testing:
```sh
gsettings get org.gnome.desktop.background picture-uri
gsettings get org.gnome.desktop.background picture-uri-dark
gsettings set org.gnome.desktop.interface color-scheme prefer-dark   # or: default
```

## Testing rules
- **Tests must never modify the real user session.** No real GSettings writes (use `MemoryBackend`) and no writes to the real `~/.local/share` (use `tempfile::TempDir`).
- Every core function gets unit tests.
- The GUI is checked by hand against the acceptance criteria. Say clearly which criteria were verified by hand.

## Style
- Follow GNOME HIG and libadwaita patterns: `adw::ToastOverlay` for feedback, `adw::AlertDialog` for confirmations, `adw::StatusPage` for empty states.
- Use `rustfmt` defaults. Clippy `pedantic` warns, and noisy lints may be relaxed with a reason.
- Commit messages: imperative mood, prefixed with the step number without the `S`, e.g. `02: add GSettings wallpaper backend`. Planning-only changes use `docs:`.
