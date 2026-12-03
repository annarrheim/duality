# AGENTS.md

Guidance for AI coding agents working on **Duality**. Read this first, then the spec for the stage you're working on.

## What this is
Duality is a GTK4/libadwaita desktop app for **Ubuntu 26.10 / GNOME Shell 51**. Users pick images from disk and save them as **light/dark wallpaper pairs**. A pair follows the system style: Duality sets `org.gnome.desktop.background` `picture-uri` (light) and `picture-uri-dark` (dark), and GNOME Shell switches between them by itself. There is **no daemon**.

- App ID: `io.github.annarrheim.Duality`, binary: `duality`
- License: GPL-3.0-or-later
- Maintainer: Anler Hernández Peral <anler86+git@gmail.com>

## Where things are
- `docs/spec.md`: overview, decisions, and the **stage index with status**. This is the source of truth.
- `docs/specs/NN-*.md`: one spec per stage, each with Goal, Depends on, Scope/Out of scope, Design notes, Tasks, Acceptance criteria and Decisions/Open questions
- `docs/screenshots/`: UI mockups (`library-light.png`, `new-pair-dark.png`). The HTML sources are in `docs/screenshots/src/`; regenerate the PNGs with `docs/screenshots/src/render.sh`.

## How to work: stage by stage
1. Work on **one stage at a time**, in order (00 → 11). Check that a stage's dependencies are **done** in `docs/spec.md` before starting it.
2. Stay within the spec's **Scope**. Anything listed under **Out of scope** belongs to a later stage, so don't pull it in early.
3. Tick the spec's task checkboxes as you go.
4. A stage is **done** only when every acceptance criterion passes. Then set its status to `done` in the `docs/spec.md` table.
5. If you hit a decision the spec doesn't cover, ask the user and record the answer in that spec's **Decisions** section. Record project-wide decisions in the table in `docs/spec.md` too.
6. Don't add features that aren't in the spec. Propose them instead.

## Decisions to respect
| Topic | Decision |
|---|---|
| Stack | Rust stable, `gtk4` (as `gtk`), `libadwaita` (as `adw`), Cargo |
| Binary | A single `duality`: no args opens the GUI, a subcommand runs the CLI (clap). The GUI starts with `run_with_args::<&str>(&[])` so GTK never sees CLI arguments. |
| UI definitions | GTK `.ui` XML composite templates in a GResource compiled by `build.rs` (`glib-build-tools`). **No Blueprint.** |
| Storage | Images are **copied** to `~/.local/share/duality/pairs/<pair-id>/{manifest.json, light.<ext>, dark.<ext>}`. Writes are atomic: build in a temporary folder, then rename. The manifest has a `version` field. |
| GNOME Settings | Write `~/.local/share/gnome-background-properties/duality-<pair-id>.xml`. **Only ever touch files with the `duality-` prefix.** |
| Wallpaper options | None in v1: no fit mode, lock screen or image edits. Don't touch `picture-options`. |
| Gallery order | Newest first |
| New-pair defaults | "Apply after adding" on, "Show in GNOME Settings" on |
| Import/export | `.duality` = zip holding `manifest.json`, `light.*` and `dark.*`. Imports are validated: no path traversal, size limit. |
| Packaging | `.deb` only, via cargo-deb. No Flatpak or Snap. |
| CI | None for now; checks run locally |
| Future | Unsplash integration (`docs/specs/90-roadmap-unsplash.md`) is not scheduled. Keep the manifest versioned and image intake in one place (`core::images`) so it can plug in later. |

## Architecture rules
```
src/main.rs      entry point: GUI or CLI dispatch
src/lib.rs       core: no GTK widgets (gio/glib allowed)
src/core/        wallpaper.rs, library.rs, images.rs, gnome_props.rs, archive.rs
src/ui/          gtk4 + libadwaita widgets
src/cli.rs       clap subcommands
data/            resources (.ui, css), .desktop, metainfo, icons, mime
```
- **`core` never depends on GTK widgets.** The GUI and the CLI are both thin layers over `core::Library`.
- GSettings access goes through the `WallpaperBackend` trait: `GSettingsBackend` for real use, `MemoryBackend` for tests.
- `Library::open(root)` takes its root folder as a parameter. Never hard-code `~/.local/share` inside core logic.
- Decode images off the main thread (`gio::spawn_blocking`). Don't block the GTK main loop.
- Errors are shown to the user as toasts in the GUI or messages in the CLI. **No panics** on user or I/O errors (`thiserror` in core).

## Commands
```sh
cargo build
cargo run                       # GUI
cargo run -- list               # CLI (from stage 08)
cargo fmt --check
cargo clippy -- -D warnings
cargo test
```
All four checks (build, fmt, clippy, test) must pass before a stage is done.

Useful for manual testing:
```sh
gsettings get org.gnome.desktop.background picture-uri
gsettings get org.gnome.desktop.background picture-uri-dark
gsettings set org.gnome.desktop.interface color-scheme prefer-dark   # or: default
```

## Testing rules
- **Tests must never modify the real user session.** No real GSettings writes (use `MemoryBackend`) and no writes to the real `~/.local/share` (use `tempfile::TempDir`, or a temporary `XDG_DATA_HOME` for CLI integration tests).
- Every core function gets unit tests. The CLI gets `assert_cmd` integration tests.
- The GUI is checked by hand against the acceptance criteria. Say clearly which criteria were verified by hand.

## Style
- Follow GNOME HIG and libadwaita patterns: `adw::ToastOverlay` for feedback, `adw::AlertDialog` for confirmations, `adw::StatusPage` for empty states.
- Use `rustfmt` defaults. Clippy `pedantic` warns, and noisy lints may be relaxed with a reason.
- Commit messages: imperative mood, prefixed with the stage, e.g. `02: add GSettings wallpaper backend`.
