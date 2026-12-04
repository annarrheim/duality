# Duality — project brief

_Last updated: 2026-12-03_

## 1. Goal
Since GNOME 42, a desktop background can have a **light variant** and a **dark variant**, and GNOME Shell switches between them when the user changes the **system style**. But neither GNOME Settings nor Ubuntu offers a way to make such a **pair** from your own images. Settings only lists pairs that some app has described in a **background-properties file**, and the stock ones ship with the OS. Today users either hand-write XML or run `gsettings` commands. Duality is a native GTK4/libadwaita app for Ubuntu 26.10 / GNOME Shell 51. It lets anyone pick two images from disk, save them as a pair, apply it, and manage a small **library** of pairs.

## 2. High-level spec
- **Primary users:** GNOME desktop users on Ubuntu 26.10 who switch between light and dark styles (manually or on a schedule) and want their own wallpapers to follow. A secondary user is the scripting user who wants the same thing from a terminal.
- **Second purpose:** a hands-on way for the author to learn GTK4/libadwaita development in Rust, so building it is worthwhile even where other apps overlap.
- **Core features:**
  1. Create a pair from two local images, with live light/dark previews and drag and drop from Files
  2. Apply a pair by setting `picture-uri` and `picture-uri-dark` in one GSettings transaction
  3. A library of saved pairs (images copied, manifest versioned), shown as a gallery, newest first
  4. Optionally list each pair in **Settings › Appearance** through a `duality-*.xml` background-properties file
- **Non-goals:**
  - Time-of-day or slideshow wallpapers, and switching the style at sunset (that's Night Theme Switcher's job)
  - Fit modes, lock-screen images, cropping or any image editing (v1)
  - Online image sources (Unsplash dropped on 2026-12-04)
  - A command line and `.duality` import/export (dropped on 2026-12-04, plan D8)
  - Any background daemon or Shell extension
  - Other desktops (KDE, Xfce) and older GNOME (< 42)
  - Flatpak packaging (Snap was added later as S15, plan D9)
- **Constraints:**
  - Targets Ubuntu 26.10, GNOME Shell 51, GTK 4.24, libadwaita 1.10
  - Rust stable, `.deb` via cargo-deb
  - Must never modify the user's session in tests
  - Only touches files it owns (`duality-` prefix)
  - GPL-3.0-or-later
  - No CI; checks run locally
- **Success criteria:**
  - A new user goes from launch to an applied custom pair in under a minute, with no terminal
  - The wallpaper keeps working after the original images are deleted or moved
  - Pairs show up and work in Settings › Appearance
  - The CLI and the GUI see the same library
  - A `.duality` file round-trips between machines
  - The `.deb` installs cleanly and launches from the app grid on a fresh Ubuntu 26.10

### Assumptions
- Ubuntu 26.10 keeps GNOME's background-properties loading and the `picture-uri-dark` key unpatched. **Verified on 2026-12-03:** a hand-written `duality-test.xml` in `~/.local/share/gnome-background-properties/` appears in Settings › Appearance after reopening it (no logout), can be selected, and the wallpaper follows the style.
- One user, one machine. There's no sync between machines beyond manual `.duality` files.
- Libraries stay small (tens of pairs), so a flat directory scan is fast enough with no index.
- An image GTK can decode for the preview can also be drawn by GNOME Shell as a background.

## 3. Architecture sketch
```mermaid
flowchart LR
  GUI["ui/ (gtk4 + libadwaita)"] --> Lib
  CLI["cli.rs (clap)"] --> Lib
  subgraph core["core (no GTK widgets)"]
    Lib[Library] --> Img["images: intake + validation"]
    Lib --> WB["WallpaperBackend trait"]
    Lib --> GP[gnome_props]
    Lib --> AR["archive (.duality)"]
  end
  WB -->|GSettingsBackend| GS[("dconf: org.gnome.desktop.background")]
  WB -.->|MemoryBackend| Tests
  Lib --> FS[("~/.local/share/duality/pairs/&lt;id&gt;/")]
  GP --> BP[("~/.local/share/gnome-background-properties/duality-*.xml")]
  GS --> Shell[GNOME Shell]
  BP --> Settings[GNOME Settings › Appearance]
```
- **Add a pair:** intake validates both images, then they are copied into `.tmp-<id>/` along with a manifest. The folder is renamed into place, the background-properties XML is synced, and the pair is applied if the user asked for it.
- **Apply:** the backend writes both URIs in one `delay()`/`apply()` transaction, and Shell does the switching from then on.
- **Startup:** `sync_gnome_properties()` repairs missing, stale and orphaned `duality-*.xml` files.

## 4. Prior art
| Project | What it does | License / price | Maturity | How it differs |
|---------|--------------|-----------------|----------|----------------|
| [Dynamic Wallpaper](https://flathub.org/en/apps/me.dusansimic.DynamicWallpaper) ([source](https://aur.archlinux.org/packages/dynamic-wallpaper)) | GTK4/libadwaita app: pick a light and a dark image, name them, and it writes a background-properties XML so the pair shows in Settings | GPL-2.0, free | Flathub; version 0.1.0 in AUR; ~31 forks and 21 open issues when last indexed; activity looks low | **Covers Duality's core.** It has no library management, no apply-from-app, no CLI and no import/export, and it is Flatpak-only. Not verified: whether it copies the images or references them in place. |
| [Dynamic Wallpaper Editor](https://flathub.org/en-GB/apps/com.github.maoschanz.DynamicWallpaperEditor) | Creates and edits GNOME XML *slideshow* wallpapers with timed transitions | GPL-3.0 (Flathub), free | Flathub, version 2.7 | Time-based slideshows, not light/dark pairs. A different meaning of "dynamic wallpaper". |
| [Variety](https://github.com/varietywalls/variety) | Wallpaper changer, downloader and manager for many desktops, with online sources (Unsplash, Wallhaven…), filters and a tray icon | GPL-3.0, free | Long-lived; packaged in Debian/Ubuntu ([0.8.13 in sid](https://packages.debian.org/sid/variety)) | Rotates wallpapers through a running process. Doesn't model light/dark pairs. GTK3/Python. |
| [Damask](https://flathub.org/apps/app.drey.Damask) | GTK4 app that sets wallpapers automatically from online sources (Wallhaven, Bing, NASA APOD, Unsplash) | GPL-3.0-or-later, free | Flathub version 0.2.0, ~7.8k installs; [GNOME Circle proposal](https://gitlab.gnome.org/Teams/Circle/-/issues/182) | Online sources and rotation; no light/dark pairing. Relevant later to the Unsplash roadmap. |
| [Night Theme Switcher](https://extensions.gnome.org/extension/2236/night-theme-switcher/) ([source](https://gitlab.com/rmnvgr/nightthemeswitcher-gnome-shell-extension)) | Shell extension that switches the system style at sunset/sunrise and can switch backgrounds too | GPL-3 per [AUR](https://aur.archlinux.org/packages/gnome-shell-extension-nightthemeswitcher) (repo index says "other") | Many releases (AUR v77) | An extension, not an app. Its page says **Ubuntu is not supported** because of Ubuntu's patched GNOME. Complementary: it flips the style, Duality supplies the pair. |
| [GNOME HIG: Backgrounds](https://developer.gnome.org/hig/reference/backgrounds.html) + background-properties XML | The platform's own mechanism: `<filename>` and `<filename-dark>` in `gnome-background-properties` | Spec, free | Stable since GNOME 42 | What Duality writes. Doing it by hand is the "manual" alternative ([It's FOSS guide](https://itsfoss.com/dark-light-wallpaper-gnome)). |

**Verdict:** **Build, while knowing the overlap.** Dynamic Wallpaper already does the minimal job: two images in, an XML entry in Settings out. A user who only wants that can install it today. Duality is worth building as a native `.deb` with a managed library, one-click apply, a CLI, portable `.duality` archives, robustness against deleted originals, and a hook for Unsplash later. None of the projects above offer those. Extending Dynamic Wallpaper isn't a good fit: it's Python/Meson, Flatpak-first, GPL-2.0 and quiet, while this project has chosen Rust and `.deb`. Building is also the point: the project is the author's way into GTK development, which no existing app replaces.

## 5. Glossary
- **AppStream metainfo:** The XML file that describes an app to software centers: summary, screenshots and releases.
- **App ID:** The reverse-DNS name that identifies the app across D-Bus, `.desktop` files, icons and GSettings. Here it is `io.github.annarrheim.Duality`.
- **Background-properties file:** An XML file in `gnome-background-properties/` (system-wide or under `~/.local/share`) that lists wallpapers for GNOME Settings to offer. It's the only way to get a custom pair into Settings › Appearance.
- **color-scheme:** The `org.gnome.desktop.interface` key (`default`, `prefer-dark`, `prefer-light`) that holds the user's chosen system style. Apps and Shell follow it.
- **Composite template:** A GTK `.ui` XML file bound to a widget subclass, which defines the widget's children declaratively.
- **Dark variant:** The image shown while the system style is dark. Stored in `picture-uri-dark`.
- **dconf:** The storage behind GSettings on GNOME. `gsettings` reads and writes it. Changes are seen immediately by everything that watches the key.
- **.duality archive:** Duality's exchange format: a zip containing `manifest.json`, `light.*` and `dark.*`.
- **Dynamic wallpaper:** *Ambiguous.* GNOME users mean either a light/dark pair (Dynamic Wallpaper app) or a time-based XML slideshow (Dynamic Wallpaper Editor, macOS "Dynamic Desktop"). This brief avoids the term and says "pair" or "slideshow".
- **GResource:** A bundle of resource files (UI templates, CSS) compiled into the binary and loaded by path at runtime.
- **GSettings:** GNOME's typed settings API. A **schema** (e.g. `org.gnome.desktop.background`) defines the keys and their types.
- **HIG:** GNOME's Human Interface Guidelines, the design rules that libadwaita apps follow.
- **libadwaita:** GNOME's widget library on top of GTK4. It provides adaptive widgets, toasts, dialogs and automatic light/dark styling.
- **Library:** In this project, Duality's folder of saved pairs, `~/.local/share/duality/pairs/`, managed by `core::Library`. Not to be confused with a code library.
- **Light variant:** The image shown while the system style is light (`default`). Stored in `picture-uri`.
- **Manifest:** The `manifest.json` file in each pair's folder: ID, name, creation time, file names, settings flag and schema `version`.
- **Orphan (XML):** A `duality-*.xml` file whose pair no longer exists. The startup sync deletes it.
- **Pair:** One light image and one dark image saved together under one name and ID. The unit Duality creates, applies, exports and deletes.
- **Pair ID:** A slug of the name plus 6 random hex characters, e.g. `alpine-3f9c2a`. Never reused.
- **picture-options:** The GSettings key for the fit mode (`zoom`, `scaled`…). Duality deliberately leaves it alone in v1.
- **picture-uri / picture-uri-dark:** The two `org.gnome.desktop.background` keys holding `file://` URIs for the light and dark variants.
- **Slot:** In the UI, the Light or Dark target where you choose or drop an image.
- **StyleManager:** The libadwaita object that tracks the system style and recolors the app to match.
- **System style:** What GNOME Settings calls "Style: Light / Dark". It's stored as `color-scheme`.
- **Toast:** A short, non-blocking notification at the bottom of a libadwaita window (`adw::Toast`). Duality uses toasts for errors and confirmations.
- **XDG data dir:** `$XDG_DATA_HOME`, by default `~/.local/share`. Tests point it at a temporary folder.
- **Zip slip / path traversal:** An archive entry named like `../../x` that writes outside the extraction folder. The importer rejects these.

## 6. Direct dependencies
| Capability | Purpose | Off-the-shelf options | From scratch | Hard part | Recommendation / risk |
|------------|---------|-----------------------|--------------|-----------|-----------------------|
| Native GNOME UI toolkit | Window, gallery, dialogs, toasts, drag and drop, automatic dark styling | gtk4-rs + libadwaita-rs (MIT) over GTK/libadwaita (LGPL) | XL · 200+ d | A whole toolkit: rendering, input, accessibility, theming | **use.** Bindings follow upstream closely. Risk: crate version features lag behind system versions (`v4_24`, `v1_10` needed explicit flags in stage 01). |
| Settings store access | Write `picture-uri`/`picture-uri-dark` atomically, read the current values | gio (MIT bindings over GLib) | M · 4–8 d | dconf/D-Bus protocol, schema types, change notification | **use.** Hidden behind the `WallpaperBackend` trait, so tests stay off the real session. |
| Image decoding and previews | Thumbnails and previews, validating that a file is an image | GTK texture loading (gdk-pixbuf / glycin) | XL · 30+ d | Many formats, untrusted input, color and EXIF orientation | **use.** Risk: GTK may decode formats that Shell can't use as a background, or the reverse. Check during intake. |
| Pair storage (library) | Copy images, versioned manifest, atomic create, list and remove | serde + serde_json (MIT/Apache) for the JSON. The logic is ours. | M · 4–8 d | Atomic rename, crash safety, ID uniqueness, manifest migrations | **build** on serde. Core of the project. |
| Background-properties XML | Render and sync `duality-*.xml` | quick-xml (MIT) or careful manual escaping | S · 1–3 d | Escaping, syncing without touching other people's files | **build** (tiny). Undocumented behavior on Ubuntu/GNOME 51 is the main risk. |
| Archive read/write | `.duality` import/export | zip crate (MIT) | L · 10–20 d | Zip format details plus **untrusted input**: traversal, zip bombs, odd encodings | **use** zip. **Build** the validation layer ourselves (S · 2–3 d). |
| CLI parsing | `list/apply/add/remove/import/export` subcommands | clap (MIT/Apache) | S · 2–3 d | Help text, error messages, shell completion | **use.** Mature and widely used. |
| Packaging | `.deb` with the desktop file, icon, metainfo and MIME type | cargo-deb (MIT) | M · 4–7 d | Debian policy, maintainer scripts, dependency resolution | **use.** Low risk. Fallback is a hand-written `debian/` folder. |
| Online image source (roadmap) | Unsplash search and download | Unsplash API with an HTTP client (reqwest, MIT/Apache) | M · 5–10 d | API terms (attribution, download pings), key management, rate limits | **later.** Legal and terms risk is the main concern. |

**Core effort (built in-house):** about **30–53 person-days** for production quality. That covers:

| Part | Person-days |
|---|---|
| Wallpaper backend | 1–2 |
| Library | 4–8 |
| Background-properties XML and sync | 1–3 |
| Archive validation | 2–3 |
| GUI: window, gallery, New Pair dialog, details pane, drag and drop | 12–20 |
| CLI | 2–4 |
| Packaging metadata | 2–3 |
| Polish (undo, search, shortcuts, README) | 4–7 |
| Manual testing on a real session | 2–3 |

Stages 00–01 are already done (about 1–2 days).

## 7. MVP and milestones
- **MVP (stages 02–03):** Pick two images, click Apply, and the wallpaper follows the system style. The images are copied, so deleting the originals doesn't break it. This proves the platform mechanism works on Ubuntu 26.10 / GNOME 51.
- **M2: usable app (04–06):** A library gallery that survives restarts, the New Pair dialog and details pane from the mockups, and drag and drop.
- **M3: platform citizen (07):** Pairs appear in Settings › Appearance.
- **M4: shippable (14, 10–11):** an installable `.deb`, polish and a README with real screenshots.

## 8. Risks and unknowns
| Risk | Kind | Likelihood / impact | Mitigation |
|------|------|---------------------|------------|
| Ubuntu's patched GNOME (Settings or Shell) treats `picture-uri-dark` or user background-properties differently | Technical | Low / High (was Medium) | **Spike done 2026-12-03:** a user-folder XML pair shows up in Settings after a reopen (no logout), can be selected, and follows the style. Resolved. |
| Overlap with Dynamic Wallpaper makes Duality redundant for most users | Product | High / Low | Accepted: the project is also a way to learn GTK development. Still lead with what's different: library, apply, CLI, archives, robustness. |
| Image formats GTK can preview but Shell can't draw (or the reverse), or huge images that slow down Shell | Technical | Medium / Medium | Validate in `core::images` against the formats Shell supports. Test HEIC, AVIF, WebP and very large images. Show a toast instead of applying a broken pair. |
| A malicious `.duality` file (traversal, zip bomb, symlinks, huge entries) | Security | Low / High | Extract into a temporary folder with an allowlist of entries and a 200 MB limit, reject symlinks, then use the atomic add path. Add fuzz and unit tests with crafted archives. |
| Rust binding crates lag behind or differ from Ubuntu's library versions | Technical / ops | Medium / Low | Pin the feature flags to the system versions (already done). Check `pkg-config` versions in the README. |
| Disk use grows because every pair copies two full-size images | Product | Medium / Low | Show sizes in the details pane. Consider deduplicating by hash later. Deleting a pair frees its space. |
| GNOME changes the background keys or the XML format in a future release | Technical | Low / High | Keep all platform access in `WallpaperBackend` and `gnome_props`, and track GNOME release notes. |
| Unsplash API terms or rate limits (roadmap) | Legal | Medium / Medium | Use a key the user supplies, store attribution in the manifest, and follow the API guidelines. Decide before scheduling. |

## 9. Open questions
- **Website and repository URL:** is `https://github.com/annarrheim/duality` correct (the About dialog, `Cargo.toml` `repository`)?
- **Distribution beyond the `.deb`:** is a PPA, or a Flathub listing later, ever in scope? It would change who competes with Dynamic Wallpaper and how.
- **Supported GNOME range:** only Ubuntu 26.10 / GNOME 51, or any GNOME ≥ 42 where it happens to work?
- **Unsplash key model (roadmap):** a key the user supplies, or a bundled one?

## Changelog
- 2026-12-03: created.
- 2026-12-03: learning GTK development added as a goal; the overlap risk downgraded to low impact.
- 2026-12-03: Ubuntu background spike passed; risk lowered.
- 2026-12-03: author name settled as "Anler Hernández Peral <anler86+git@gmail.com>" everywhere; open question removed.
- 2026-12-04: the image-format risk is settled by spike S13. GNOME Shell 51 draws JPEG, PNG, WebP, HEIC, JPEG XL, TIFF, BMP and SVG, and images up to 16K. It does not draw AVIF, although GTK previews it. `core::images` accepts the drawable formats, up to 16384 px per side and 200 MB. See the Decisions in spec 06.
- 2026-12-04: scope cut (plan D8, user decision): the CLI, `.duality` import/export and the Unsplash roadmap are dropped to keep the app small. The rows about them in the glossary, dependency table and risks are kept for the record only.
