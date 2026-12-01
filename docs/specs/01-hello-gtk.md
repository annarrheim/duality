# 01 · Hello GTK

## Goal
`cargo run` opens an empty libadwaita window titled **Duality**. It has a header bar and follows the system light/dark style.

## Depends on
00

## Scope
- Dependencies: `gtk4` (renamed `gtk`), `libadwaita` (renamed `adw`), plus `glib-build-tools` as a build dependency
- `adw::Application` with the app ID `io.github.annarrheim.Duality`
- `DualityWindow`, an `adw::ApplicationWindow` subclass with a composite template (`.ui` file in a GResource compiled by `build.rs`)
- Header bar containing:
  - the title "Duality"
  - a primary menu with **About Duality** and **Quit**
- About dialog (`adw::AboutDialog`) with the version, GPL-3.0 license and website
- Accelerators: Ctrl+Q quits, Ctrl+W closes the window
- An empty state (`adw::StatusPage`, "No wallpaper pairs yet") as the content

## Out of scope
- Any wallpaper logic
- The .desktop file and icons (stage 10). While developing, the app runs without them.

## Design notes
- Layout:
  ```
  src/ui/mod.rs
  src/ui/window.rs
  data/resources/resources.gresource.xml
  data/resources/ui/window.ui
  build.rs   # glib_build_tools::compile_resources
  ```
- Enable the libadwaita feature flag that matches the version on Ubuntu 26.10, e.g. `features = ["v1_7"]` or newer. Check with `pkg-config --modversion libadwaita-1`.
- Keep `main.rs` small: it builds the application and calls `run()`. Stage 08 adds CLI dispatch in front of it.

## Tasks
- [x] Add the dependencies and `build.rs`
- [x] Write the window template and its Rust subclass
- [x] Add the app actions `app.quit` and `app.about`, and set their accelerators
- [x] Add the empty state status page

## Acceptance criteria
- `cargo run` shows the window with the header bar, menu and empty state
- Running `gsettings set org.gnome.desktop.interface color-scheme prefer-dark` while the app is open switches it to dark immediately, and `default` switches it back
- About and Quit both work
- fmt, clippy and test still pass

## Decisions
- The UI is written as GTK `.ui` XML composite templates, not Blueprint, so no extra build tools are needed.
- libadwaita `v1_10` and gtk4 `v4_24` features match Ubuntu 26.10 (libadwaita 1.10, GTK 4.24). gtk4 needs a version feature for `gtk::Accessible` to be exported.

## Open questions
- About dialog website: `https://github.com/annarrheim/duality` is a placeholder taken from the app ID. Confirm it once the repository exists.
