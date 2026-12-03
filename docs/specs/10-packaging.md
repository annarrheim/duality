# 10 · Packaging (.deb)

## Goal
`cargo deb` produces a `.deb`. Installing it with `sudo apt install ./duality_*.deb` on Ubuntu 26.10 puts Duality in the app grid and gives it its icon.

## Depends on
01–09

## Scope
- `data/io.github.annarrheim.Duality.desktop`:
  - `Exec=duality %F`
  - `Categories=GTK;GNOME;Utility;DesktopSettings;`
- `data/io.github.annarrheim.Duality.metainfo.xml` (AppStream), with a description, screenshots (from `docs/screenshots`), releases and `content_rating`
- Icons:
  - `data/icons/hicolor/scalable/apps/io.github.annarrheim.Duality.svg`
  - `data/icons/hicolor/symbolic/apps/io.github.annarrheim.Duality-symbolic.svg`
- A `[package.metadata.deb]` section in `Cargo.toml`:
  ```toml
  [package.metadata.deb]
  maintainer = "Anler Hernández Peral <anler86+git@gmail.com>"
  depends = "$auto, libgtk-4-1, libadwaita-1-0"
  section = "graphics"
  assets = [
    ["target/release/duality", "usr/bin/", "755"],
    ["data/io.github.annarrheim.Duality.desktop", "usr/share/applications/", "644"],
    ["data/io.github.annarrheim.Duality.metainfo.xml", "usr/share/metainfo/", "644"],
    ["data/icons/hicolor/scalable/apps/*", "usr/share/icons/hicolor/scalable/apps/", "644"],
    ["data/icons/hicolor/symbolic/apps/*", "usr/share/icons/hicolor/symbolic/apps/", "644"],
  ]
  ```
- Handling files passed to the app (`gio::ApplicationFlags::HANDLES_OPEN`): opening 1 or 2 images opens New Pair. `main.rs` then runs the app with its real arguments instead of `run_with_args(&[])`, since there is no CLI (D8).

## Out of scope
- Publishing to a PPA or apt repository
- Flatpak or Snap

## Design notes
- Validate the packaging files with `desktop-file-validate`, `appstreamcli validate` and `lintian` on the produced `.deb`.
- A small `scripts/build-deb.sh` runs `cargo build --release`, then `cargo deb --no-build`.
- Uninstalling leaves the user's data (`~/.local/share/duality`) in place. Document how to remove it manually.

## Tasks
- [ ] Design the icon: a circle split light/dark, in line with GNOME icon guidelines
- [ ] Write the desktop, metainfo and MIME files, and validate them
- [ ] Add the cargo-deb configuration and the build script
- [ ] Add the `open` handler to the application

## Acceptance criteria
- `scripts/build-deb.sh` produces `target/debian/duality_<ver>_amd64.deb`
- `lintian` shows no errors, and `desktop-file-validate` and `appstreamcli validate` pass
- After installing, Duality appears in the app grid with its icon and launches
- Opening one or two images with Duality from Files opens New Pair with them
- `sudo apt remove duality` removes everything outside `$HOME`

## Open questions
- Is there an icon concept, or should one be designed?

## Changelog
- 2026-12-04: the `.duality` MIME type, its import-on-open handling and the shell completions are removed by the scope cut (plan D8). Any acceptance criterion about `.duality` files no longer applies.
