# S15 — Snap package: spec

_Last updated: 2026-12-04 · Plan: [project-plan.md](../project-plan.md#s15--snap-package) · Status: done_

## Summary
Ship Duality as a strictly confined snap on the Snap Store, alongside the `.deb`. The snap is built by `snapcraft` on `base: core26` with the `gnome` extension, so GTK 4.24 and libadwaita 1.10 come from the shared `gnome-core26` content snap. Two `personal-files` plugs give the sandbox write access to the **real** `~/.local/share/duality` and `~/.local/share/gnome-background-properties`, so the snap and the `.deb` share one library and the GNOME Settings listing keeps working. The app learns to find the real home inside the sandbox and to tell the user how to connect the plugs while the store's auto-connect approval is pending.

## Context
- **Brief refs:** §6 "Packaging"; non-goals (Snap is no longer a non-goal, plan D9)
- **Builds on:**
  - S10: `data/` desktop file, metainfo, icons, gschema; `scripts/build-deb.sh`; `HANDLES_OPEN`
  - S11: the window-state GSettings schema `io.github.annarrheim.Duality`; `scripts/release.sh`; the README's install and data-removal sections
  - S07: `Library::with_gnome_properties(dir)` and `sync_gnome_properties()`
  - S03: `Library::open(root)`, with atomic writes through `.tmp-<id>` folders **inside** `pairs/`, so renames never cross filesystems
- **Current code:**
  - `glib::user_data_dir()` is called directly in `src/ui/window.rs` (`open_library`) and in three places in `src/ui/new_pair_dialog.rs`.
  - Library errors are `LibraryError::Io { path, source }`. `io_message` already turns `PermissionDenied` into "`<path>` isn't writable".
  - The window shows startup errors as toasts.
- **Glossary terms used:** pair, library, apply, GNOME Settings listing (background-properties XML)

## Acceptance criteria
Sharpened from the plan entry. Criteria marked *(manual)* are checked by hand on Ubuntu 26.10.
- [x] AC1 — `scripts/build-snap.sh` produces `target/snap/duality_<version>_amd64.snap` (`base: core26`, `gnome` extension, `confinement: strict`). `snapcraft pack` reports no errors. `review-tools.snap-review` reports no errors other than the store-declaration ones: the two `declaration-snap-v2:plugs_installation:<plug>:personal-files` errors and `declaration-snap-v2:slots_connection:dbus-duality:dbus`. Those can only be cleared by a store declaration (task 8).
- [x] AC2 *(manual)* — After `sudo snap install --dangerous ./duality_*.snap` and the two `snap connect` commands from the README, Duality appears in the app grid with its icon and launches.
- [x] AC3 *(manual)* — Applying a new pair sets `picture-uri` and `picture-uri-dark` to files under the **real** `~/.local/share/duality/pairs/` (not `~/snap/…`), and switching `color-scheme` switches the wallpaper.
- [x] AC4 *(manual)* — A pair with "Show in GNOME Settings" on is listed in Settings › Appearance.
- [x] AC5 *(manual)* — The snap and the `.deb` share one library: a pair created with one shows up in the other.
- [x] AC6 *(manual + unit)* — With the plugs disconnected, Duality shows an alert naming the exact `snap connect` commands instead of only "isn't writable". Outside a snap, the messages are unchanged.
- [x] AC7 *(manual)* — Picking images with the file chooser, dropping them from Files, and "Open With Duality" from Files all work for images in `~/Pictures`.
- [x] AC8 *(manual)* — The window size and the selected pair are remembered across restarts (the app's own schema is found inside the snap).
- [x] AC9 *(manual)* — Installing a second build over the first (a new revision) keeps the wallpaper and the library. `sudo snap remove --purge duality` leaves `~/.local/share/duality` and the `duality-*.xml` files in place.
- [x] AC10 — `scripts/release.sh` puts `duality_<version>_amd64.snap` in the release zip and in `SHA256SUMS`.
- [x] AC11 *(manual, user)* — The name `duality` is registered, a build is uploaded to the `edge` channel, and the `personal-files` auto-connect request is filed on the Snapcraft forum. Its link is recorded under *Decisions* below.
- [x] AC12 — The README documents installing from the store, the two `snap connect` commands, and removing snap data. `cargo build`, `fmt --check`, `clippy -D warnings` and `test` pass.

## Design

### Overview
```mermaid
graph LR
  subgraph snap["duality snap (strict)"]
    UI["ui::paths::data_home()"] -->|SNAP_REAL_HOME/.local/share| LIB[core::Library]
  end
  LIB -->|personal-files: wallpaper-library| D["~/.local/share/duality"]
  LIB -->|personal-files: gnome-background-properties| G["~/.local/share/gnome-background-properties/duality-*.xml"]
  LIB -->|gsettings plug| GS[(dconf: org.gnome.desktop.background)]
  GS --> Shell[GNOME Shell, unconfined] --> D
  G --> Settings[GNOME Settings, unconfined]
```
- `core` is unchanged except for one helper on `LibraryError`. The roots are still passed in (`Library::open(root)`); only the UI's way of computing them changes.
- Images the user picks reach the app through the home interface, or through the document portal (`/run/user/<uid>/doc/…`). Both are local paths that `core::images` reads and copies as it does today.

### Design decisions
| Decision | Chosen | Rejected alternatives | Why |
|----------|--------|-----------------------|-----|
| Confinement and data location (user decision, 2026-12-04) | Strict confinement, plus `personal-files` **write** plugs for `$HOME/.local/share/duality` and `$HOME/.local/share/gnome-background-properties` | Snap-private data in `$SNAP_USER_COMMON` without the Settings listing; classic confinement | It keeps the Settings listing and one library shared with the `.deb`. Classic is rarely granted to a GUI app. `$SNAP_USER_DATA` is versioned per revision, so stored wallpaper paths would break after refreshes. |
| Channel (user decision) | Snap Store (`edge` first, then `stable` once auto-connect is approved), plus the `.snap` in the GitHub release zip | Release zip only | Store refreshes keep users current. The zip covers people without store access. |
| Architectures (user decision) | `amd64` only | `amd64` + `arm64` through remote-build | Matches the `.deb` and the only tested machine |
| Base and runtime | `base: core26` + `extensions: [gnome]` (snapcraft ≥ 9.2) | `core24` + `gnome-46-2404`; bundling GTK | `gnome-core26` ships GTK 4.24 (`libgtk-4.so.1.2400.0`), and its libadwaita exports exactly the same symbols as Ubuntu 26.10's 1.10.0. So the `v4_24` and `v1_10` features hold. core24's GNOME 46 is too old, and bundling GTK costs size and security updates. |
| Plug names | `wallpaper-library`, `gnome-background-properties` | `dot-local-share-duality`, … | Store reviewers ask for names that mean something to users, because users see them in `snap connections` and `snap connect`. |
| Finding the real home | `$SNAP_REAL_HOME/.local/share` when `$SNAP` is set; `glib::user_data_dir()` otherwise | Reading `getpwuid`; honouring `XDG_DATA_HOME` in the snap | snapd sets `SNAP_REAL_HOME` (≥ 2.46; 26.10 ships 2.78). Inside a snap, `XDG_DATA_HOME` is rewritten to the private folder, and the plugs only cover `$HOME/.local/share`. |
| Missing-access message | A one-time `adw::AlertDialog` naming the plug(s) and `snap connect` commands, shown when a library write or open fails with `PermissionDenied` inside a snap | A toast; calling `snapctl is-connected` | A command doesn't fit a toast. Mapping the error needs no subprocess and also catches a plug that is connected but whose permissions are wrong. |
| `gsettings` plug | Declared explicitly | Relying on the extension | On core26 the gnome extension no longer adds `gsettings` automatically. Both the wallpaper keys and the window state need it. |
| Version | Read from `Cargo.toml` in `override-pull` (`craftctl set version`). Summary and description come from the metainfo through `parse-info`. | Hard-coding them in `snapcraft.yaml` | One source of truth, as with the `.deb` |
| Build host | `snapcraft pack` in an LXD container (snapcraft's default) | `--destructive-mode` | The host is 26.10 and core26 is 26.04, so destructive mode would link against the wrong libraries. |
| Release zip | `release.sh` always builds and includes the `.snap` | An opt-in `--snap` flag | The user chose to ship both. An opt-in flag would let releases drift. |

### Files
| Path | New / modified | Responsibility |
|------|----------------|----------------|
| `snap/snapcraft.yaml` | new | The snap definition (see Interfaces) |
| `scripts/build-snap.sh` | new | Checks for `snapcraft`, runs `snapcraft pack --output target/snap/`, prints the path |
| `src/ui/paths.rs` | new | `data_home()`, `library_root()`, `gnome_properties_dir()`, `snap_name()`; a pure `data_home_from` with unit tests |
| `src/ui/mod.rs` | modified | `mod paths;` |
| `src/ui/window.rs` | modified | `open_library()` uses `paths`. Shows the snap-access alert on startup failure and on `PermissionDenied` from apply, remove and sync. |
| `src/ui/new_pair_dialog.rs` | modified | Its three `glib::user_data_dir()` calls use `paths` |
| `src/core/library.rs` | modified | `LibraryError::is_permission_denied(&self) -> bool`, with a test |
| `scripts/release.sh` | modified | Runs `build-snap.sh`, then adds the `.snap` to the zip and to `SHA256SUMS` |
| `.gitignore` | modified | Ignore `*.snap`, `parts/`, `stage/`, `prime/` (in case of a destructive-mode run) |
| `README.md` | modified | "From the Snap Store" install section, `snap connect`, snap data removal, building the snap |

### Interfaces

**`snap/snapcraft.yaml`.** Keys marked `verify` are checked against `snapcraft expand-extensions` and the snapcraft 9.2 docs when the file is written.
```yaml
name: duality
title: Duality
base: core26
adopt-info: duality            # summary, description, icon, version
grade: stable
confinement: strict
license: GPL-3.0-or-later
website: https://github.com/annarrheim/duality
source-code: https://github.com/annarrheim/duality
issues: https://github.com/annarrheim/duality/issues
platforms:
  amd64:

apps:
  duality:
    command: bin/duality       # verify: the rust plugin installs to $CRAFT_PART_INSTALL/bin
    extensions: [gnome]
    common-id: io.github.annarrheim.Duality
    desktop: usr/share/applications/io.github.annarrheim.Duality.desktop
    plugs:
      - home
      - gsettings
      - wallpaper-library
      - gnome-background-properties

plugs:
  wallpaper-library:
    interface: personal-files
    write:
      - $HOME/.local/share/duality
  gnome-background-properties:
    interface: personal-files
    write:
      - $HOME/.local/share/gnome-background-properties

parts:
  duality:
    plugin: rust
    source: .
    parse-info: [usr/share/metainfo/io.github.annarrheim.Duality.metainfo.xml]
    override-pull: |
      craftctl default
      craftctl set version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
    override-build: |
      craftctl default
      install -Dm644 data/io.github.annarrheim.Duality.desktop \
        "$CRAFT_PART_INSTALL/usr/share/applications/io.github.annarrheim.Duality.desktop"
      install -Dm644 data/io.github.annarrheim.Duality.metainfo.xml \
        "$CRAFT_PART_INSTALL/usr/share/metainfo/io.github.annarrheim.Duality.metainfo.xml"
      install -Dm644 data/icons/hicolor/scalable/apps/io.github.annarrheim.Duality.svg \
        "$CRAFT_PART_INSTALL/usr/share/icons/hicolor/scalable/apps/io.github.annarrheim.Duality.svg"
      install -Dm644 data/icons/hicolor/symbolic/apps/io.github.annarrheim.Duality-symbolic.svg \
        "$CRAFT_PART_INSTALL/usr/share/icons/hicolor/symbolic/apps/io.github.annarrheim.Duality-symbolic.svg"
      # Schema dir: the one GSETTINGS_SCHEMA_DIR names in `snapcraft expand-extensions` (verify)
      install -Dm644 data/io.github.annarrheim.Duality.gschema.xml \
        "$CRAFT_PART_INSTALL/usr/share/glib-2.0/schemas/io.github.annarrheim.Duality.gschema.xml"
      glib-compile-schemas "$CRAFT_PART_INSTALL/usr/share/glib-2.0/schemas"
```
- The rust plugin builds `--release` with the repo's `rust-toolchain.toml` (stable). If the plugin ignores that file, set `rust-channel: stable` (verify).
- Build dependencies (`pkg-config`, the GTK and libadwaita `.pc` files, `glib-compile-resources` for `build.rs`) come from `gnome-core26-sdk`, which the extension adds as a build snap. Add `build-packages` only for whatever `snapcraft pack` reports as missing.

**`src/ui/paths.rs`**
```rust
/// The real `~/.local/share`, also inside a snap.
pub fn data_home() -> PathBuf;
/// `data_home()/duality`, the root passed to `Library::open`.
pub fn library_root() -> PathBuf;
/// `data_home()/gnome-background-properties`.
pub fn gnome_properties_dir() -> PathBuf;
/// `Some("duality")` inside a snap (`$SNAP_NAME`), else `None`.
pub fn snap_name() -> Option<String>;

/// Pure, for tests: `snap` = `$SNAP`, `real_home` = `$SNAP_REAL_HOME`.
fn data_home_from(snap: Option<&OsStr>, real_home: Option<&OsStr>, fallback: PathBuf) -> PathBuf;
```
| `snap` | `real_home` | Result |
|---|---|---|
| unset | any | `fallback` (= `glib::user_data_dir()`, unchanged `.deb` behaviour) |
| set | set, non-empty, absolute | `real_home/.local/share` |
| set | unset, empty or relative | `fallback`, with a `glib::g_warning!` that data will be snap-private |

**`src/core/library.rs`**
```rust
impl LibraryError {
    /// True for `Io` errors whose source kind is `PermissionDenied`.
    pub fn is_permission_denied(&self) -> bool;
}
```

**Snap-access alert** (`src/ui/window.rs`)
```rust
/// Shows the snap-access alert once per run if `err` is a permission error inside a snap.
/// Returns true if it showed it (or already had), so callers skip their usual toast.
fn explain_snap_access(&self, err: &LibraryError) -> bool;
```
- Heading: "Duality Needs Access to Your Wallpaper Folders"
- Body: "Duality runs as a snap and can't write to ~/.local/share yet. Run these commands in a terminal, then restart Duality:", followed by a selectable monospace label:
  ```
  snap connect duality:wallpaper-library
  snap connect duality:gnome-background-properties
  ```
  Use `snap_name()` for `duality`, so a renamed snap still prints the right commands.
- One response, "OK". A `Cell<bool>` on the window stops it from showing twice.

### Data model
No change. The on-disk layout, `manifest.json` and `duality-<id>.xml` stay exactly as in S03 and S07. They live in the same real-home folders for both packages.

### Key logic
None beyond the `data_home_from` table above.

### Errors and edge cases
| Case | Behaviour |
|------|-----------|
| Plugs not connected (before store approval, or after `snap install --dangerous`) | `Library::open` fails with `PermissionDenied`, so the alert shows (AC6). The gallery stays empty. |
| Only `gnome-background-properties` disconnected | The library works. The first sync, apply or toggle fails with `PermissionDenied` on the XML, so the alert shows. |
| `~/.local/share/duality` doesn't exist yet | `Library::open` creates it. The personal-files write rule covers `duality{,/,/**}`, so `mkdir` is allowed (verify in AC2 on a user without the folder). |
| Image picked from outside home or from a hidden folder | The file chooser goes through the portal, giving a `/run/user/<uid>/doc/…` path that is readable and gets copied. "Open With" with a path the sandbox can't read fails in `images::check`, so the existing toast shows. |
| Image on removable media | Readable only through the portal (file chooser or drop). `removable-media` is out of scope. |
| `.deb` and snap both installed | Two "Duality" entries in the app grid, sharing one library and the same dconf state. Documented in the README; nothing to code. |
| Snap refresh or revert | The paths don't depend on the revision, so the wallpaper keeps working (AC9) |
| `snap remove --purge` | Removes only `~/snap/duality` (unused). The real-home data stays, and the README explains how to remove it. |
| Custom `XDG_DATA_HOME` outside the snap | The `.deb` honours it; the snap ignores it (documented limitation) |
| Name `duality` already reserved on the store | Stop and ask the user for another name. Keep `common-id` and the app ID unchanged. |

### Security, performance, observability
- **Security:** The sandbox can write two folders in the user's home, one of which other apps share (`gnome-background-properties`). The app still only touches `duality-*` files there (AGENTS.md rule). No new network or system access.
- **Performance budget:** Startup inside the snap is within 1 s of the `.deb` on the same machine (manual check). Size target: the `.snap` stays under 15 MB because GTK comes from the content snap.
- **Logging / metrics:** One `g_warning!` for the missing `SNAP_REAL_HOME` fallback. Nothing else.

### Configuration
| Key | Default | Meaning |
|-----|---------|---------|
| `$SNAP`, `$SNAP_NAME`, `$SNAP_REAL_HOME` | set by snapd | Read by `ui::paths` only |

### New dependencies
| Package | Version | License | Why |
|---------|---------|---------|-----|
| snapcraft (snap, build tool only) | ≥ 9.2 (needed for gnome + core26) | GPL-3.0 | Builds the snap |
| lxd (snap, build tool only) | latest/stable, verify | AGPL-3.0 | snapcraft's build container |
| review-tools (snap, check only) | latest/stable, verify | GPL-3.0 | `snap-review` for AC1 |

No new crates.

## Test plan
| Test | Level | Covers | Fixtures |
|------|-------|--------|----------|
| `paths::tests::outside_snap_uses_fallback` | unit | AC3, AC5 | none |
| `paths::tests::snap_uses_real_home` | unit | AC3, AC5 | none |
| `paths::tests::snap_without_real_home_falls_back` (unset, empty, relative) | unit | edge cases | none |
| `library::tests::permission_denied_is_detected` (read-only `TempDir`, `open` or `add` fails) and a non-permission error returns false | unit | AC6 | `TempDir`, chmod 0o555 |
| `build-snap.sh` + `snap-review` | build | AC1 | snapcraft, LXD |
| Install, connect, launch, apply, Settings, `.deb` interop, disconnected-plug alert, chooser, drop, Open With, window state, refresh, remove | manual, Ubuntu 26.10 | AC2–AC9 | two images in `~/Pictures`; the `.deb` |
| `unzip -l` on the release zip and `sha256sum -c` | build | AC10 | a clean, tagged tree |

Tests never set the real process environment: `data_home_from` takes its inputs as arguments.

## Tasks
<!-- Tier: haiku | sonnet | opus. "Uses" lists the spec sections an implementer needs. -->
1. [x] **Build tooling ready** — tier: manual (user) — files: none — uses: New dependencies — done when `snapcraft --version` reports ≥ 9.2 and `lxd init --auto` has run. Installing snaps and LXD changes the system, so the user runs it: `sudo snap install snapcraft --classic && sudo snap install lxd && sudo lxd init --auto && sudo usermod -aG lxd $USER`.
2. [x] **Real-home paths** — tier: sonnet — files: `src/ui/paths.rs` (new), `src/ui/mod.rs`, `src/ui/window.rs`, `src/ui/new_pair_dialog.rs` — uses: Interfaces (`paths`) — done when the four `glib::user_data_dir()` call sites use `paths`, the three `paths` tests pass, and all four cargo checks pass.
3. [x] **Permission helper and snap-access alert** — tier: sonnet — files: `src/core/library.rs`, `src/ui/window.rs` — uses: Interfaces (`is_permission_denied`, Snap-access alert), Errors — done when the library test passes. The startup error and the apply, remove and sync error paths call `explain_snap_access` before toasting. Outside a snap, the behaviour is unchanged.
4. [x] **snapcraft.yaml and build script** — tier: opus — files: `snap/snapcraft.yaml`, `scripts/build-snap.sh`, `.gitignore` — uses: Interfaces (snapcraft.yaml), Design decisions — done when `scripts/build-snap.sh` produces `target/snap/duality_<version>_amd64.snap` and the `verify` keys are resolved against `snapcraft expand-extensions`, with the actual values recorded in Decisions. `snap-review` reports no errors (AC1).
5. [x] **Manual checks** — tier: manual (user + agent) — files: this spec — uses: Acceptance criteria — done when AC2–AC9 are checked on Ubuntu 26.10 and the results noted here.
6. [x] **Release script** — tier: haiku — files: `scripts/release.sh` — uses: Design decisions (Release zip) — done when the zip lists the `.snap` and `sha256sum -c SHA256SUMS` passes inside it (AC10). The script's header comment names the new requirement (snapcraft).
7. [x] **Docs** — tier: haiku — files: `README.md` — uses: Files, Errors (`.deb`+snap, purge, `XDG_DATA_HOME`) — done when the README has "From the Snap Store" (`sudo snap install duality`, the two `snap connect` lines, noted as needed until the store approves auto-connect), snap data removal and "Building the snap" (AC12).
8. [x] **Store** — tier: manual (user) — files: this spec (Decisions) — uses: Design decisions (Channel) — done when `snapcraft login`, `snapcraft register duality` and `snapcraft upload --release=edge target/snap/duality_*.snap` have run. The forum post in *store-requests* asks for `personal-files` auto-connect for `wallpaper-library` and `gnome-background-properties`, explaining why each path is needed, and for the `dbus-duality` session-bus slot (`io.github.annarrheim.Duality`). Its link is recorded here (AC11).

## Estimate
2–4 person-days. That's about 0.5 d for code (tasks 2–3), 1–1.5 d for snapcraft.yaml iterations in LXD, 0.5–1 d for manual checks, and 0.5–1 d for release, docs and store. The store's review time is outside this estimate, and promoting to `stable` waits on it.

## Deferred
- Store review of revision 1 and the auto-connect grant ([forum request](https://forum.snapcraft.io/t/personal-files-and-d-bus-request-for-duality/54794)), then the release to `edge` → user, waiting on the store
- Promote `edge` → `stable` once the store grants auto-connect, and drop the README's `snap connect` note → no step needed (a release task)
- `arm64` builds → new step needed
- `removable-media` plug for "Open With" on USB drives → new step needed if anyone asks
- Flatpak → still not planned (D9 covers snap only)

## Open questions
- Will the store grant **auto-connect** for a write plug on the shared `gnome-background-properties` folder? If it's refused, the README's `snap connect` step stays permanent. A fallback (hide the Settings toggle when the plug is disconnected) would be a new step.

## Decisions
- 2026-12-04 (user): strict confinement with `personal-files` for the real `~/.local/share`; Snap Store plus the release zip; `amd64` only.
- 2026-12-04 (user): snapcraft 9.2.2 and LXD 6.10.2 are installed, and the user is in the `lxd` group. The user is logged in to the store, and the name `duality` is registered (public, 2026-12-04T10:21:41Z), so the snap name stays `duality`. Task 8 still needs the upload to `edge` and the forum request.
- 2026-12-04 (T4, `verify` keys resolved by the first build): `command: bin/duality` (the rust plugin runs `cargo install --locked --root $CRAFT_PART_INSTALL`). The schema lands in `usr/share/glib-2.0/schemas`, and the extension's launcher puts `$SNAP/usr/share` on `XDG_DATA_DIRS` and compiles schemas from there, so no `environment:` is needed. `rust-channel` isn't needed, because `rust-toolchain.toml` selects stable (1.100.1). `--output` takes a directory. No `build-packages` were needed. The `.snap` is 528 KiB.
- 2026-12-04: building in LXD needed `ufw` to allow `lxdbr0` (in, route in, route out) on the dev machine. Docker's rules didn't block it.
- 2026-12-04 (T8): revision 1 (1.0.1, amd64) was uploaded with `--release=edge` and is held for manual review because of the three declaration flags: https://dashboard.snapcraft.io/snaps/duality/revisions/1/. The forum request is filed: https://forum.snapcraft.io/t/personal-files-and-d-bus-request-for-duality/54794 (personal-files for both plugs and the `dbus-duality` slot).
- 2026-12-04: `gnome-core26` (revision 40) was checked on this machine: GTK `libgtk-4.so.1.2400.0`, and libadwaita's exported symbols are identical to the host's `1.10.0-0ubuntu2`. So core26 meets the crate features.

## Changelog
- 2026-12-04 — created.
- 2026-12-04 — AGENTS.md and the brief were updated for D9 together with the plan, so they're no longer part of task 7.
- 2026-12-04 — T2–T3: `snap_name()` returns `"duality"` when `$SNAP` is set but `$SNAP_NAME` is empty or missing. The alert is hooked into the startup open, apply, delete and settings-sync paths; the rename, replace-image and new-pair errors still only toast.
- 2026-12-04 — AC1 reworded: snap-review counts the `personal-files` store-declaration check as an error (FAIL), not a notice. Those two errors are expected and only clear through the store request. One lint warning remains, `contact` missing (not an error).
- 2026-12-04 — review fixes: the snap build drops the copied host `target/`; the alert uses `$SNAP_INSTANCE_NAME` first, so parallel installs get the right command; after the alert has shown once, later permission errors show the usual toast instead of nothing; `.gitignore` entries are anchored to the repo root.
- 2026-12-04 — first install by hand: the app wouldn't start ("Failed to register: … Request to own name refused by policy"). As a GApplication it owns its app ID on the session bus, so `snapcraft.yaml` gains a `dbus` slot, `dbus-duality` (`bus: session`, `name: io.github.annarrheim.Duality`). snap-review flags this slot for store review too, so it joins the task 8 request.
- 2026-12-04 — after changing `snapcraft.yaml`, run `snapcraft clean` before the next build. A reused build container otherwise reruns the pull step and stops with "variable 'version' can be set only once".
- 2026-12-04 — T5: AC2–AC9 checked by hand by the user on Ubuntu 26.10 with the build that has the D-Bus slot, AC6 with both plugs disconnected. Renaming a pair keeps its `pairs/<id>/` folder name; that's by design, because the ID is stable since S03.
- 2026-12-04 — closed (user decision): AC10 and the AC11 forum request are deferred; see Deferred.
- 2026-12-04 — AC11 and task 8 done: the forum request is filed. The store review and the release to `edge` are outside this step.
- 2026-12-04 — AC10 and task 6 checked with the v1.1.0 release: `duality-1.1.0.zip` holds `duality_1.1.0_amd64.deb` and `duality_1.1.0_amd64.snap`, and `sha256sum -c` passes on the zip and on `SHA256SUMS`.
