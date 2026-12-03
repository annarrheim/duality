# 10 · Packaging (.deb)

## Goal
`cargo deb` produces a `.deb`. Installing it with `sudo apt install ./duality_*.deb` on Ubuntu 26.10 puts Duality in the app grid and gives it its icon.

## Depends on
01–07, 13, 14 (08 and 09 were dropped, plan D8)

## Scope
- `data/io.github.annarrheim.Duality.desktop`:
  - `Exec=duality %F`
  - `Categories=GTK;GNOME;Settings;DesktopSettings;`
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

## Interfaces (pinned for implementation)
**Icon** (user decision): the app icon looks like a pair card from the gallery.
- **Shape:** a landscape rounded rectangle, the thumbnail, centred on the 128×128 canvas. It's about 112×80 with a radius of about 12, plus a subtle shadow or bottom edge, following the GNOME app icon guidelines.
- **Content:** a light scene (pale sky and a sun over soft hills) fills the card. A dark scene (night sky, moon and the same hills in dark tones) fills the **lower-right triangle**, clipped along the diagonal from bottom-left to top-right. This matches `SplitThumbnail` in `src/ui/thumbnail.rs`.
- **Symbolic icon** (16×16, `#2e3436` fill, single colour): the same rounded rectangle as an outline, with the lower-right triangle filled.
- Both are plain hand-written SVG, with no embedded bitmaps, no fonts and no external references.

**Desktop file** (`data/io.github.annarrheim.Duality.desktop`):
```ini
[Desktop Entry]
Name=Duality
Comment=Light and dark wallpaper pairs that follow the system style
Exec=duality %F
Icon=io.github.annarrheim.Duality
Terminal=false
Type=Application
Categories=GTK;GNOME;Settings;DesktopSettings;
Keywords=wallpaper;background;dark;light;
MimeType=image/jpeg;image/png;image/webp;image/heif;image/heic;image/jxl;image/tiff;image/bmp;image/svg+xml;
StartupNotify=true
DBusActivatable=false
```

**Metainfo** (`data/io.github.annarrheim.Duality.metainfo.xml`):
- `component type="desktop-application"`;
- `id` `io.github.annarrheim.Duality`;
- `metadata_license` CC0-1.0;
- `project_license` GPL-3.0-or-later;
- name, summary "Light and dark wallpaper pairs that follow the system style", and a 2-paragraph description;
- `developer id="io.github.annarrheim"` with the name "Anler Hernández Peral";
- `launchable type="desktop-id"`;
- `url type="homepage"` `https://github.com/annarrheim/duality`;
- `provides/binary` duality;
- `content_rating type="oars-1.1"`, empty;
- `releases`: `0.1.0`, dated 2026-12-04;
- `requires/display_length` ≥ 720 (the minimum window width);
- `supports/control` pointing and keyboard;
- screenshots with the URLs `https://raw.githubusercontent.com/annarrheim/duality/main/docs/screenshots/library-light.png` (default) and `.../new-pair-dark.png`, each with a caption.

**Open handling:**
- `ui::run()` builds the app with `gio::ApplicationFlags::HANDLES_OPEN` and calls `app.run()` with the real arguments.
- `connect_open(|app, files, _|)` presents the window (creating it if needed), then calls `window.open_files(files)`.
- `DualityWindow::open_files(&self, files: &[gio::File])`:
  - 0 files do nothing;
  - more than 2 show the toast "Open one or two images";
  - a file without a local `path()` shows "Only local files are supported";
  - otherwise it opens the New Pair dialog exactly as the + button does (factor the creation into a shared helper), then calls `dialog.prefill(paths)`.
- `NewPairDialog::prefill(&self, paths: Vec<PathBuf>)` sends the first path to the Light slot and the second to the Dark slot, through `load_preview`. That keeps the format check and the name pre-fill.

## Tasks
1. [x] **Icons**: tier: sonnet. Files: the two icon SVGs. Uses: Interfaces (Icon). Done when both files are valid SVG (`xmllint --noout`) and render (`gdk-pixbuf` loads them).
2. [x] **Desktop and metainfo files, cargo-deb config and build script**: tier: haiku. Files: `data/io.github.annarrheim.Duality.desktop`, `data/io.github.annarrheim.Duality.metainfo.xml`, `Cargo.toml` (`[package.metadata.deb]` as in Scope), `scripts/build-deb.sh`. Uses: Scope, Interfaces (Desktop file, Metainfo). Done when `desktop-file-validate` and `appstreamcli validate --no-net` pass.
3. [x] **Open handler**: tier: sonnet. Files: `src/main.rs`, `src/ui/mod.rs`, `src/ui/window.rs`, `src/ui/new_pair_dialog.rs`. Uses: Interfaces (Open handling). Done when build, fmt, clippy and test pass.

## Acceptance criteria
- [x] `scripts/build-deb.sh` produces `target/debian/duality_<ver>_amd64.deb` (`duality_0.1.0_amd64.deb`)
- [x] `lintian` shows no errors, and `desktop-file-validate` and `appstreamcli validate` pass
- [x] After installing, Duality appears in the app grid with its icon and launches
- [x] Opening one or two images with Duality from Files opens New Pair with them
- [x] `sudo apt remove duality` removes everything outside `$HOME`

## Decisions
- **Two lintian warnings accepted** (2026-12-04). lintian reports no errors. It warns `no-manual-page`, because a GUI app has no man page, and `wrong-name-for-changelog-of-native-package`, because cargo-deb always names the file `changelog.Debian.gz`. Neither affects installing or running the app.
- **Website URL** (2026-12-04, user decision, plan D3): `https://github.com/annarrheim/duality` is confirmed. The metainfo screenshots point at that repo's raw files.
- **Icon concept** (2026-12-04, user decision): it looks like a pair card from the gallery (see Interfaces).
- **MimeType lists the accepted image formats** (2026-12-04), so Files offers "Open With Duality" for exactly the formats `core::images` accepts (S13).

## Changelog
- 2026-12-04: the `.duality` MIME type, its import-on-open handling and the shell completions are removed by the scope cut (plan D8). Any acceptance criterion about `.duality` files no longer applies.
- 2026-12-04: tasks tiered (2 sonnet, 1 haiku), interfaces pinned, and the URL and icon decided.
- 2026-12-04: the desktop entry's Categories gain `Settings`, because `desktop-file-validate` hints that `DesktopSettings` belongs under it.
- 2026-12-04, review fixes:
  - the version is native (`revision = ""`), so the file is `duality_0.1.0_amd64.deb`;
  - `debian/changelog` (Debian format) and a DEP-5 `debian/copyright` (with `Files: *` and the pointer to `/usr/share/common-licenses/GPL-3`) are shipped through cargo-deb's `changelog` and `license-file`;
  - the package description is shortened to "Light and dark wallpaper pairs that follow the GNOME style", with a plain-text `extended-description` instead of the README;
  - `depends = "$auto"`, because shlibdeps already adds the versioned GTK and libadwaita entries;
  - `prefill` loads Dark only after Light finishes, so the name always comes from the Light image;
  - opening files while a New Pair dialog is open reuses that dialog.
- 2026-12-04: the user-facing note on removing `~/.local/share/duality` and the `duality-*.xml` files by hand moves to the S11 README.
