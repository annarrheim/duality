# Duality: Spec

Duality is a GTK4/libadwaita app for Ubuntu 26.10 (GNOME Shell 51). You pick images from disk and save them as **light/dark wallpaper pairs**. The pair follows the system style: GNOME shows the light image in light mode and the dark image in dark mode.

This file is the overview and the index. The detailed work is split into stage specs in [`specs/`](specs/). Each stage ends with a goal you can demo.

## Decisions

| Topic | Decision |
|---|---|
| Name / app ID | Duality, `io.github.annarrheim.Duality` |
| Stack | Rust (stable), gtk4-rs, libadwaita-rs, built with Cargo |
| Dynamic behavior | Follows the system light/dark style only. Duality sets `org.gnome.desktop.background` `picture-uri` and `picture-uri-dark`, and GNOME Shell switches between them by itself, so no daemon is needed |
| Storage | Selected images are copied to `~/.local/share/duality/pairs/<pair-id>/` together with a `manifest.json` |
| UI features | Pairs library (gallery), live light/dark previews, drag and drop, GNOME Settings integration |
| Wallpaper options | None in v1: no fit mode, lock screen or image edits |
| Extras | Command line (`list`, `apply`, `add`, `remove`), import/export of pairs as `.duality` archives |
| Packaging | `.deb` via cargo-deb |
| Roadmap | Unsplash search and download |
| License | GPL-3.0-or-later |
| Binary | A single `duality`: no args opens the GUI, a subcommand runs the CLI |
| CI | None for now; checks run locally |
| UI definitions | GTK `.ui` XML composite templates (no Blueprint) |
| Gallery order | Newest first |
| New-pair defaults | "Apply after adding" on, "Show in GNOME Settings" on |
| Maintainer | Anler Hernández Peral <anler86+git@gmail.com> |

## Stages

Work through the stages in order. Each one is a branch or pull request, and it's marked **done** only when its acceptance criteria pass.

| # | Spec | Goal | Status |
|---|---|---|---|
| 00 | [Repository setup](specs/00-repository-setup.md) | `cargo build/fmt/clippy/test` all pass in a fresh git repo | done |
| 01 | [Hello GTK](specs/01-hello-gtk.md) | An empty Duality libadwaita window opens | todo |
| 02 | [Wallpaper setter](specs/02-wallpaper-setter.md) | Pick 2 images, click Apply, and the wallpaper follows dark mode | todo |
| 03 | [Pair storage](specs/03-pair-storage.md) | Applied images are copied, so deleting the originals doesn't break the wallpaper | todo |
| 04 | [Library gallery](specs/04-library-gallery.md) | Saved pairs appear in a grid and can be applied or deleted; the library survives restarts | todo |
| 05 | [New Pair dialog and details pane](specs/05-new-pair-and-details.md) | The UI flows from the mockups work | todo |
| 06 | [Drag and drop](specs/06-drag-and-drop.md) | Images dragged from Files work on slots, previews and the gallery | todo |
| 07 | [GNOME Settings integration](specs/07-gnome-settings-integration.md) | Pairs appear in Settings › Appearance | todo |
| 08 | [Command line](specs/08-cli.md) | `duality list/apply/add/remove` work against the same library | todo |
| 09 | [Import/export](specs/09-import-export.md) | A pair round-trips through a `.duality` file | todo |
| 10 | [Packaging](specs/10-packaging.md) | `cargo deb` produces a `.deb` that installs and launches from the app grid | todo |
| 11 | [Polish and README](specs/11-polish-and-readme.md) | Undo, search, shortcuts and a final README with real screenshots | todo |
| 90 | [Roadmap: Unsplash](specs/90-roadmap-unsplash.md) | Not scheduled | later |

## Architecture (target)

```
src/
  main.rs          # entry point: no args → GUI, subcommand → CLI
  lib.rs           # duality core: no GTK widgets, unit-tested
  core/
    wallpaper.rs   # WallpaperBackend trait + GSettings implementation   (02)
    library.rs     # Pair, Manifest, Library (add/list/remove/apply)     (03)
    gnome_props.rs # gnome-background-properties XML                     (07)
    archive.rs     # .duality import/export                              (09)
  ui/              # gtk4 + libadwaita widgets, composite templates      (01+)
  cli.rs           # clap subcommands                                    (08)
data/              # .desktop, metainfo, icons, gresource .ui files
docs/              # spec.md (this file), specs/, screenshots/
```

The rule is that `core` never depends on GTK widgets, so it can be tested headless and shared by the GUI and the CLI.

## Spec template

Every spec has these sections: **Goal · Depends on · Scope / Out of scope · Design notes · Tasks · Acceptance criteria · Open questions**.

## Mockups

See [`screenshots/`](screenshots/) (regenerate with `screenshots/src/render.sh`):
- `library-light.png`: main window in light mode, with the pairs library, the selected pair's light/dark desktop previews and the Settings integration switch
- `new-pair-dark.png`: the "New Pair" dialog in dark mode, with an image being dragged from Files onto the dark slot
