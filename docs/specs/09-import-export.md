# 09 · Import/export

> **Dropped on 2026-12-04 (plan D8, user decision).** Duality stays GUI-only. This spec is kept for the record only; don't implement it.

## Goal
A pair can be exported to a single `.duality` file and imported on another machine or account, from both the GUI and the CLI.

## Depends on
05 (Export button), 08 (CLI)

## Scope
- File format: a zip archive with the extension `.duality` and MIME type `application/x-duality`:
  ```
  manifest.json      # same schema as stage 03 (id may be regenerated on import)
  light.<ext>
  dark.<ext>
  ```
- GUI:
  - **Export…** in the details pane opens a save dialog, with `<name>.duality` as the default file name
  - **Import…** in the header bar opens a file dialog that can import several `.duality` files at once
- CLI:
  - `duality export <id|name> [-o file]`
  - `duality import <file>... [--apply]`
- If an imported pair has the same ID as an existing one, it gets a new ID. If the name is taken, it's suffixed: "Alpine (2)".
- Validation: reject archives without a manifest, with an unsupported `version`, with unexpected entries, with path traversal (`../`) or with more than 200 MB uncompressed

## Out of scope
- Bundles of several pairs in one archive (possible later)
- Drag and drop of `.duality` files, in or out: import only through **Import…** (and the CLI), export only through **Export…** (user decision, 2026-12-03)

## Design notes
- `src/core/archive.rs` uses the `zip` crate. Images are stored without compression, since JPEG and PNG are already compressed.
- Import extracts into a temporary folder, validates, then reuses the atomic `Library::add` path from stage 03.
- Registering the MIME type (shared-mime-info XML) and opening `.duality` files with Duality on double-click both happen in stage 10.

## Tasks
- [ ] Add the archive writer and reader, with tests for round-trip, path traversal, oversize and a missing manifest
- [ ] Add the Export and Import actions to the GUI
- [ ] Add the CLI subcommands

## Acceptance criteria
- Exporting Alpine, deleting it and importing the file gives an identical pair with the same images and name
- Importing the same file twice gives "Alpine" and "Alpine (2)"
- A crafted zip with a `../evil` entry is rejected with an error and writes nothing
- `duality export Alpine -o /tmp/a.duality && duality import /tmp/a.duality` works

## Open questions
None.

## Decisions
- **The container stays zip, not HEIC** (2026-12-03). HEIC would move the untrusted-input risk into a more complex image decoder, re-encode the images with quality loss, and need the manifest kept in XMP metadata. Path traversal is handled with the `zip` crate's `enclosed_name()`. Importing macOS `.heic` light/dark wallpapers is not planned.
- **No drag and drop for archives** (2026-12-03, user decision). S06 now covers only the New Pair slots, so there is no gallery drop target to extend. `.duality` files are imported through **Import…** and exported through **Export…**, plus the CLI.
