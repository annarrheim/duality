# 08 · Command line

> **Dropped on 2026-12-04 (plan D8, user decision).** Duality stays GUI-only. This spec is kept for the record only; don't implement it.

## Goal
`duality` with no arguments opens the GUI, and `duality <subcommand>` manages the same library from a terminal or script.

## Depends on
03 (library), 07 (so CLI changes keep GNOME Settings in sync)

## Scope
```
duality                                    # opens the GUI
duality list [--json]                      # id, name, applied marker
duality apply <id|name>
duality add --light <file> --dark <file> [--name <name>] [--apply] [--no-settings]
duality remove <id|name> [--yes]
duality current                            # prints the applied pair, or "none"
duality --help | --version
```
- Exit codes: `0` for success, `1` for a user error (not found, bad file), `2` for a system error (I/O, GSettings)
- `list` prints a human-readable table by default and machine-readable output with `--json`
- `remove` asks for confirmation on a TTY unless `--yes` is given. When not on a TTY it refuses without `--yes`.
- Shell completions (bash, zsh, fish) generated with `clap_complete` and installed by the `.deb` in stage 10

## Out of scope
- `import`/`export` subcommands, which are added in stage 09
- A long-running daemon. None is needed.

## Design notes
- Parse with `clap` (derive). In `main.rs`, if a subcommand is present, run the CLI and exit. Otherwise start the GTK app with `app.run_with_args::<&str>(&[])` so GTK never sees CLI arguments.
- Look up pairs by exact ID first, then by case-insensitive name. If several names match, print an error listing them.
- An open GUI should notice CLI changes. Watch the `pairs/` folder with `gio::FileMonitor` and reload the model when it changes.

## Tasks
- [ ] Add the clap definitions and dispatch in `main.rs`
- [ ] Implement each subcommand on top of `Library` and `GSettingsBackend`
- [ ] Add integration tests with `assert_cmd` that use a temporary `XDG_DATA_HOME` and the memory backend through a hidden `--backend memory` flag or an environment variable
- [ ] Add the GUI folder monitor
- [ ] Add completion generation behind a hidden `duality completions <shell>` subcommand

## Acceptance criteria
- `duality add --light a.jpg --dark b.jpg --name Test --apply` makes the wallpaper change
- `duality list` shows Test as applied, and `duality list --json | jq` parses
- With the GUI open, `duality remove Test --yes` makes the card disappear within about a second
- `duality apply nope` exits with code 1 and a clear message

## Open questions
None. Stage 00 settled on a single `duality` binary.
