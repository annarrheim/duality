# Duality

Light and dark wallpaper pairs that follow the GNOME system style.

Pick two images from disk, save them as a pair, and apply it. GNOME Shell then switches between the light and dark wallpaper by itself when the style changes. There is no background daemon.

![Duality library with a light pair](docs/screenshots/library-light.png)

## Features

- **Library gallery**: pairs are listed newest first, each with a split light/dark thumbnail.
- **New Pair dialog**: name the pair and fill the Light and Dark slots with **Choose…** or by dragging images from Files.
- **Crop**: **Crop…** under each slot cuts the image to your screen's aspect ratio, and the scissors button in the details pane crops a saved pair's image. The pair keeps the cropped copy that GNOME uses, plus the full original, so you can crop it again later from the original. Your original file on disk is untouched. Hold Shift when you press **Crop** in the crop dialog to keep only the cropped copy. Cropping a saved pair back to the whole image restores the original, and **Replace** drops it. Kept originals use extra disk space.
- **"Show in GNOME Settings"** and **"Apply after adding"** switches, both on by default.
- **Details pane**: rename a pair (pencil button or double-click), toggle Show in GNOME Settings, replace or crop the light or dark image, Apply, or Delete.
- **Missing images**: if an image file is deleted from disk, the details pane marks that image with a warning icon and a placeholder preview, and its crop button is disabled. Replace it to fix the pair.
- **Undo** toasts for Apply and Delete.
- **Search** by name: type or press Ctrl+F.
- **Open With**: open one or two images from Files with "Open With Duality".
- **Remembers** the window size, maximized state and selected pair.
- Minimum window size of 720 × 500.

![New Pair dialog in dark style](docs/screenshots/new-pair-add.png)

![Crop dialog with a box at the screen's aspect ratio](docs/screenshots/crop.png)

### Keyboard shortcuts

| Shortcut | Action |
|---|---|
| Ctrl+N | New Pair |
| Ctrl+F | Search |
| Enter (or double-click) | Apply the selected pair |
| Delete | Delete the selected pair |
| Ctrl+W | Close window |
| Ctrl+Q | Quit |

## How it works

When you apply a pair, Duality sets two GSettings keys of the `org.gnome.desktop.background` schema, always together:

| Key | Value |
|---|---|
| `picture-uri` | light wallpaper |
| `picture-uri-dark` | dark wallpaper |

Duality copies your images, so the pair keeps working if the originals move or are deleted.

### Folder layout

```
~/.local/share/duality/
└── pairs/
    └── alpine-3f9c2a/          one folder per pair (<slug>-<6 hex digits>)
        ├── manifest.json
        ├── light.jpg
        └── dark.png
```

Writes are atomic: a pair is built in a temporary folder and renamed into place.

This is the layout for the `.deb` package and source builds. The snap keeps the same layout under `~/snap/duality/common/pairs/`.

### Manifest

Each pair has a `manifest.json`:

```json
{
  "version": 1,
  "id": "alpine-3f9c2a",
  "name": "Alpine",
  "created": "2026-12-04T18:00:00Z",
  "light": { "file": "light.jpg", "original_name": "alpine-day.jpg" },
  "dark": { "file": "dark.png", "original_name": "alpine-night.png" },
  "show_in_settings": true
}
```

| Field | Meaning |
|---|---|
| `version` | Manifest format version (currently `1`) |
| `id` | Folder name and pair identifier |
| `name` | Name shown in the library |
| `created` | Creation time, RFC 3339. The library lists newest first. |
| `light`, `dark` | Stored `file` in the pair folder and the `original_name` it came from |
| `show_in_settings` | Whether a background-properties file is written |

### GNOME Settings

With "Show in GNOME Settings" on, Duality writes `~/.local/share/gnome-background-properties/duality-<id>.xml`, which lists the pair in Settings › Appearance:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE wallpapers SYSTEM "gnome-wp-list.dtd">
<wallpapers>
  <wallpaper deleted="false">
    <name>Alpine</name>
    <filename>/home/you/.local/share/duality/pairs/alpine-3f9c2a/light.jpg</filename>
    <filename-dark>/home/you/.local/share/duality/pairs/alpine-3f9c2a/dark.png</filename-dark>
    <options>zoom</options>
    <shade_type>solid</shade_type>
    <pcolor>#000000</pcolor>
    <scolor>#000000</scolor>
  </wallpaper>
</wallpapers>
```

Duality only ever creates, updates or deletes files named `duality-*.xml`. Other files in that folder are never touched.

Window state (size, maximized, selected pair) is stored in the `io.github.annarrheim.Duality` GSettings schema.

## Requirements

- Ubuntu 26.10 (GNOME 51) or GNOME 51+

## Installation

### From the Snap Store

```sh
sudo snap install duality
sudo snap connect duality:gnome-background-properties
```

The `snap connect` command is needed until the Snap Store approves automatic connection. Without it, pairs still apply, but they can't be listed in Settings › Appearance. Duality shows this command when it first tries to list one.

The snap keeps its library in `~/snap/duality/common/pairs/`, not in `~/.local/share/duality`, so the snap and the `.deb` package have separate libraries. Both write their Settings entries to `~/.local/share/gnome-background-properties/duality-<id>.xml`. If you install both, two "Duality" entries appear in the app grid.

### From a `.deb` package

Build tools needed once. Rust is installed with [rustup](https://rustup.rs); `rust-toolchain.toml` selects the stable channel.

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev
cargo install cargo-deb
```

```sh
./scripts/build-deb.sh
sudo apt install ./target/debian/duality_*_amd64.deb
```

### From source

Needs the same build packages and Rust as above.

```sh
cargo run
```

### Building the snap

Needs snapcraft 9.2 or newer and LXD, which snapcraft uses to build in a container:

```sh
sudo snap install snapcraft --classic
sudo snap install lxd
sudo lxd init --auto
sudo usermod -aG lxd $USER
```

Log out and back in so the `lxd` group takes effect, then build:

```sh
./scripts/build-snap.sh
```

The snap is written to `target/snap/duality_<version>_amd64.snap`. To install a local build, run the connect command from [From the Snap Store](#from-the-snap-store) after it:

```sh
sudo snap install --dangerous ./target/snap/duality_*_amd64.snap
```

## Usage

1. **Create a pair.** Click the **+** button (New Pair) or press Ctrl+N. Enter a name, then choose a light and a dark image with **Choose…** or drag them from Files onto the slots. Optionally click **Crop…** under a slot to cut the image to your screen's ratio. Click **Add to Library**.
2. **Apply it.** Double-click its card, or select it and press Enter or click **Apply**. The pair is now the wallpaper, and GNOME picks the light or dark image with the system style. A toast offers **Undo**.
3. **Manage it.** The details pane lets you rename a pair, change whether it shows in GNOME Settings, replace or crop either image (a crop keeps the original, so it can be re-cropped), or delete it. Delete also shows an **Undo** toast for a few seconds before the files are removed.
4. **Find it.** Press Ctrl+F and type part of the name.
5. **Open from Files.** Right-click one or two images, choose **Open With Duality**, and the New Pair dialog opens with them filled in.

### Removing your data

Uninstalling the package leaves your pairs and settings in place. To remove them, run these before `apt remove`, while the GSettings schema is still installed:

```sh
gsettings reset-recursively io.github.annarrheim.Duality
sudo apt remove duality
rm -rf ~/.local/share/duality ~/.local/share/gnome-background-properties/duality-*.xml
```

The `rm` step can run at any time. `gsettings reset-recursively` only works while the package is installed.

For the snap, the library is in `~/snap/duality/common`. Delete your pairs in Duality first, which also removes their GNOME Settings entries. Then run:

```sh
sudo snap remove --purge duality
dconf reset -f /io/github/annarrheim/Duality/
```

`--purge` deletes `~/snap/duality`, including all pairs. The snap doesn't touch the `.deb`'s data.

If you removed the snap without deleting the pairs first, delete the leftover Settings entries with:

```sh
rm -f ~/.local/share/gnome-background-properties/duality-*.xml
```

This glob also removes the entries of `.deb` pairs. If the `.deb` is installed too, delete its pairs in Duality instead.

Removing the snap's data makes the applied wallpaper fall back to GNOME's default.

## Supported image formats

| Format | Accepted |
|---|---|
| JPEG | yes |
| PNG | yes |
| WebP | yes |
| HEIC / HEIF | yes |
| JPEG XL | yes |
| TIFF | yes |
| BMP | yes |
| SVG | yes |
| AVIF | no, GNOME Shell can't draw it |

Files are checked by their content, not their extension. Limits: 16384 px per side and 200 MB per file.

## Data locations

| Path | Contents |
|---|---|
| `~/.local/share/duality/pairs/<id>/` | Copied images and `manifest.json` for each pair (`.deb` and source builds) |
| `~/snap/duality/common/pairs/<id>/` | Copied images and `manifest.json` for each pair (snap only) |
| `~/.local/share/gnome-background-properties/duality-<id>.xml` | Settings › Appearance entry for each pair that shows in GNOME Settings |
| GSettings `io.github.annarrheim.Duality` | Window size, maximized state, selected pair |
| GSettings `org.gnome.desktop.background` | `picture-uri` and `picture-uri-dark`, set when you apply a pair |

To remove all data, see [Removing your data](#removing-your-data).

## Scope

Duality deliberately doesn't:

- have a command-line interface;
- import or export archives;
- fetch wallpapers from online sources;
- change fit mode or the lock screen, or edit images beyond the New Pair crop (GNOME's wallpaper options are left alone).

## Contributing

Duality follows a spec-driven workflow: brief → plan → spec → code. Read `AGENTS.md` first, then:

- `docs/project-brief.md`: goals and background
- `docs/project-plan.md`: steps, status and decisions
- `docs/specs/`: one implementation spec per step

Before sending a change, run the checks:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests never touch your real session: they use an in-memory GSettings backend and temporary folders.

### Releasing

1. Bump the version in `Cargo.toml`, the metainfo `<releases>` and `debian/changelog`, then commit.
2. Tag the commit: `git tag -a v<version> -m "Duality <version>"`.
3. Run `./scripts/release.sh` (or `./scripts/release.sh --sign` to sign `SHA256SUMS` with your GPG key). It refuses a dirty tree or an untagged `HEAD`, runs the checks, builds the `.deb` and the `.snap` and writes `target/release-artifacts/duality-<version>.zip` and its `.sha256`.
4. Push and upload: `git push origin main v<version>`, then attach both files to the GitHub release (for example with `gh release create`).

The zip contains the `.deb`, the `.snap`, `README.md`, `LICENSE` and `SHA256SUMS`. To verify a download, run `sha256sum -c duality-<version>.zip.sha256`, then unzip and run `sha256sum -c SHA256SUMS`. For a signed release, also run `gpg --verify SHA256SUMS.asc SHA256SUMS`.

To publish the snap to the Snap Store's edge channel, run `snapcraft upload --release=edge target/snap/duality_<version>_amd64.snap`.

## License

Duality is free software, released under the [GNU General Public License v3.0 or later](LICENSE).
