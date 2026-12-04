# S16 — Snap library in SNAP_USER_COMMON: spec

_Last updated: 2026-12-04 · Plan: [project-plan.md](../project-plan.md#s16--snap-library-in-snap_user_common) · Status: done_

## Summary
Follow the Snap Store review of S15 ([forum](https://forum.snapcraft.io/t/personal-files-and-d-bus-request-for-duality/54794)). Inside the snap, the pair library moves from the real `~/.local/share/duality` to `$SNAP_USER_COMMON` (`~/snap/duality/common`), and the `wallpaper-library` `personal-files` plug is dropped. The `gnome-background-properties` plug stays, because only XML files in that folder put a pair in Settings › Appearance, and the Wallpaper portal can set only one image, not a light/dark pair. The `.deb` is unchanged.

## Context
- **Brief refs:** §6 "Packaging"
- **Builds on:**
  - S15: `src/ui/paths.rs` (`data_home`, `library_root`, `gnome_properties_dir`, `snap_name`), `explain_snap_access` in `src/ui/window.rs`, `LibraryError::is_permission_denied`, `snap/snapcraft.yaml`, the README's snap sections
  - S03: `Library::open(root)` puts pairs under `root/pairs/<id>/`
- **Current code:** `library_root()` is `data_home()/duality` in both packages. The alert lists both `snap connect` commands for any `PermissionDenied`.
- **Glossary terms used:** pair, library, apply, GNOME Settings listing

## Acceptance criteria
- [x] AC1 — Inside the snap, new pairs are stored under `~/snap/duality/common/pairs/<id>/`, and after Apply, `picture-uri` and `picture-uri-dark` point there *(manual)*. Outside a snap, the root is still `~/.local/share/duality` *(unit)*.
- [x] AC2 — `snap/snapcraft.yaml` has no `wallpaper-library` plug. A clean build passes, and `snap-review` reports only the `gnome-background-properties` `personal-files` and `dbus-duality` declaration errors.
- [x] AC3 *(manual)* — With `gnome-background-properties` connected, the pair shows in Settings › Appearance and switches with the style. A refresh (reinstalling the build) keeps the wallpaper.
- [x] AC4 *(manual + unit)* — With `gnome-background-properties` disconnected, the library works, and the first Settings sync shows the alert with **one** command: `snap connect duality:gnome-background-properties`. A permission error on any other path doesn't show the alert.
- [x] AC5 — The README's snap sections describe one `snap connect` command, the library in `~/snap/duality/common`, that it isn't shared with the `.deb`, and how to remove the data. All four cargo checks pass.

## Design

### Design decisions
| Decision | Chosen | Rejected alternatives | Why |
|----------|--------|-----------------------|-----|
| Snap library location (user decision, 2026-12-04, after store review) | `$SNAP_USER_COMMON` as the `Library::open` root, so pairs live in `~/snap/duality/common/pairs/<id>/` | Keeping `personal-files` for `~/.local/share/duality` | The reviewer asked for it. The path doesn't change between revisions, and GNOME Shell runs unconfined, so it can read it. Losing the library shared with the `.deb` is acceptable. |
| Keep `gnome-background-properties` | Keep the plug and explain on the forum | The Wallpaper portal | `org.freedesktop.portal.Wallpaper.SetWallpaperURI` takes one image (GNOME sets it for both styles) and can't add entries to Settings' list. |
| Alert scope | Only for `PermissionDenied` on a path inside `gnome_properties_dir()` | Any `PermissionDenied` | A library error in `$SNAP_USER_COMMON` isn't fixed by a plug, so naming one would mislead. |
| Migration | None | Copying pairs from `~/.local/share/duality` | The snap hasn't reached any channel, so no user has data there. A tester's old pairs stay with the `.deb`, and a wallpaper they applied keeps pointing there. |
| Missing `$SNAP_USER_COMMON` | Fall back to `data_home()/duality`, with a `g_warning!` | Failing | It mirrors S15's `SNAP_REAL_HOME` fallback. snapd always sets it. |

### Files
| Path | New / modified | Responsibility |
|------|----------------|----------------|
| `src/ui/paths.rs` | modified | `library_root()` returns `$SNAP_USER_COMMON` inside a snap; pure `library_root_from` with tests |
| `src/core/library.rs` | modified | `LibraryError::io_path(&self) -> Option<&Path>`, with a test |
| `src/ui/window.rs` | modified | `explain_snap_access` narrowed to the Settings folder, with one command |
| `snap/snapcraft.yaml` | modified | Remove the `wallpaper-library` plug, both in `plugs:` and in the app's list |
| `README.md` | modified | Snap install and removal sections, and the file table if it mentions the snap |

### Interfaces
**`src/ui/paths.rs`**
```rust
/// `Library::open` root: `$SNAP_USER_COMMON` inside a snap, else `data_home()/duality`.
pub fn library_root() -> PathBuf;

/// Pure, for tests: `snap` = `$SNAP`, `user_common` = `$SNAP_USER_COMMON`.
fn library_root_from(snap: Option<&OsStr>, user_common: Option<&OsStr>, data_home: PathBuf) -> PathBuf;
```
| `snap` | `user_common` | Result |
|---|---|---|
| unset | any | `data_home/duality` |
| set | set, non-empty, absolute | `user_common` |
| set | unset, empty or relative | `data_home/duality`, with a `g_warning!` |

`data_home()` and `gnome_properties_dir()` are unchanged (the real `~/.local/share` through `SNAP_REAL_HOME`).

**`src/core/library.rs`**
```rust
impl LibraryError {
    /// The path of an `Io` error, if any.
    pub fn io_path(&self) -> Option<&Path>;
}
```

**Alert** (`explain_snap_access`): it shows only if `snap_name()` is `Some`, `err.is_permission_denied()`, and `err.io_path()` starts with `paths::gnome_properties_dir()`. The body becomes "Duality runs as a snap and can't add pairs to GNOME Settings yet. Run this command in a terminal, then restart Duality:", followed by the selectable label `snap connect {snap}:gnome-background-properties`. The heading becomes "Duality Needs Access to GNOME Settings". The show-once and return-value behaviour stays as fixed in S15.

### Errors and edge cases
| Case | Behaviour |
|------|-----------|
| `gnome-background-properties` disconnected | The library works, Apply works (gsettings), and the sync or toggle fails, so the alert shows once and later errors toast |
| `snap remove duality` | snapd deletes `~/snap/duality`, pairs included. The applied wallpaper falls back to GNOME's default, and leftover `duality-*.xml` files point at missing images. The README says to delete the pairs in Duality first, or to remove the XML files afterwards. |
| Tester with S15 data in `~/.local/share/duality` | It isn't shown in the snap; it's still the `.deb`'s library. Nothing is moved. |
| `.deb` and snap both installed | Two separate libraries. Both write `duality-<id>.xml` files with different IDs, so they don't collide. |

## Test plan
| Test | Level | Covers | Fixtures |
|------|-------|--------|----------|
| `paths::tests::library_root_outside_snap` | unit | AC1 | none |
| `paths::tests::library_root_in_snap_uses_user_common` | unit | AC1 | none |
| `paths::tests::library_root_without_user_common_falls_back` (unset, empty, relative) | unit | edge cases | none |
| `library::tests::io_path_is_reported` (`Io` returns its path; a non-`Io` error returns `None`) | unit | AC4 | `TempDir` |
| Clean `build-snap.sh` + `snap-review` | build | AC2 | snapcraft, LXD |
| Install, apply, `gsettings get`, Settings, refresh, and a disconnected plug | manual | AC1, AC3, AC4 | two images |

## Tasks
1. [x] **Library root and alert scope** — tier: sonnet — files: `src/ui/paths.rs`, `src/core/library.rs`, `src/ui/window.rs` — uses: Interfaces, Errors — done when the four new tests pass and all four cargo checks pass.
2. [x] **Drop the plug, rebuild** — tier: haiku — files: `snap/snapcraft.yaml` — uses: AC2 — done when `snapcraft clean && scripts/build-snap.sh` succeeds and `snap-review` lists only the `gnome-background-properties` and `dbus-duality` declaration errors.
3. [x] **README** — tier: haiku — files: `README.md` — uses: Design decisions, Errors (removal, `.deb` + snap) — done when AC5's content is there and no snap text still mentions `wallpaper-library` or a shared library. Use no concrete versions.
4. [x] **Manual checks** — tier: manual (user) — done when AC1, AC3 and AC4 are checked. Install with `sudo snap install --dangerous`, which keeps the existing connections; disconnect `wallpaper-library` first if it's still listed.
5. [x] **Store** — tier: manual (user) — done when the forum reply is posted and the new build is uploaded with `--release=edge`.

## Estimate
0.5–1 person-day, plus the store's review time.

## Deferred
- Promoting to `stable` once the store approves → a release task

## Decisions
- 2026-12-04 (user): accept the reviewer's `$SNAP_USER_COMMON` suggestion; keep requesting `gnome-background-properties`.

## Changelog
- 2026-12-04 — created after the store review of S15.
- 2026-12-04 — T1: `library_root_from` takes `data_home: &Path` instead of `PathBuf`, because clippy's `needless_pass_by_value` fails under `-D warnings`.
- 2026-12-04 — done: AC1, AC3 and AC4 checked by hand by the user on the 1.1.1 snap. Released as v1.1.1 on GitHub and uploaded as store revision 2 (`edge`, held for review). The forum reply is posted.
