# 11 · Polish and README

## Goal
v1.0 is ready: small usability features, robust error handling, and a complete `README.md` with real screenshots.

## Depends on
10

## Scope
**Usability**
- Undo after Apply: the "Wallpaper set to Alpine" toast has an **Undo** button that restores the previous `picture-uri` and `picture-uri-dark` values
- Undo after Delete: the toast "Alpine deleted · Undo". The deletion is soft until the toast times out, and then the files are removed.
- Search: `gtk::SearchBar` with a filter model by name, opened with Ctrl+F or by typing
- Keyboard accelerators:

  | Keys | Action |
  |---|---|
  | Ctrl+N | New Pair |
  | Ctrl+O | Import |
  | Ctrl+F | Search |
  | Enter | Apply the selected pair |
  | Delete | Delete the selected pair |
  | Ctrl+Q | Quit |

- The window size and the selected pair are remembered with a GSettings schema `io.github.annarrheim.Duality`, installed by the `.deb`

**Robustness**
- A pair with missing or corrupt images shows a warning card ("Images missing") instead of crashing, with a **Remove** action
- Clear messages when the disk is full or the folder isn't writable

**README.md** (final), with these sections:
1. Title, tagline, hero screenshot
2. Features
3. How it works: the GSettings keys, the folder layout, the background-properties XML and the manifest format
4. Requirements: Ubuntu 26.10 or GNOME 51+
5. Installation: `.deb`, and building from source
6. Usage: a GUI walkthrough, plus how to remove user data after `apt remove` (`~/.local/share/duality` and `~/.local/share/gnome-background-properties/duality-*.xml`; moved from S10)
7. Supported image formats
8. Data locations, and how to remove all data
9. Scope: what Duality deliberately doesn't do (no CLI, archives or online sources)
10. Contributing (fmt, clippy, tests, the spec workflow) and License

**Screenshots**: replace the HTML mockups with real captures of the app, and keep the mockup sources for history.

## Out of scope
- New features beyond the spec
- Translations

## Tasks
- [ ] Add the undo toasts for Apply and Delete
- [ ] Add search and the accelerators
- [ ] Add the GSettings schema for window state and the stage-10 packaging changes for it
- [ ] Add the missing-image handling
- [ ] Write the README and take the real screenshots
- [ ] Tag `v1.0.0`

## Acceptance criteria
- Apply, then Undo, restores the exact previous wallpaper (including a stock GNOME one)
- Delete, then Undo, keeps the pair. Without Undo, the files are gone about 5 seconds later.
- Typing "dun" in the gallery filters to Dunes
- Every claim in the README can be checked against the running app
- A fresh Ubuntu 26.10 VM can install the `.deb` from the README instructions alone

## Open questions
None.

## Changelog
- 2026-12-04: the README drops the CLI examples and the Unsplash roadmap after the scope cut (plan D8).
