# 07 · GNOME Settings integration

## Goal
Pairs with **Show in GNOME Settings** turned on appear in **Settings › Appearance › Background** as light/dark wallpapers, and picking one there works. Turning the switch off or deleting the pair removes it from Settings.

## Depends on
05 (the switch exists), 03 (storage)

## Scope
- For each pair with `show_in_settings = true`, write `~/.local/share/gnome-background-properties/duality-<pair-id>.xml`:
  ```xml
  <?xml version="1.0" encoding="UTF-8"?>
  <!DOCTYPE wallpapers SYSTEM "gnome-wp-list.dtd">
  <wallpapers>
    <wallpaper deleted="false">
      <name>Alpine</name>
      <filename>/home/USER/.local/share/duality/pairs/alpine-3f9c2a/light.jpg</filename>
      <filename-dark>/home/USER/.local/share/duality/pairs/alpine-3f9c2a/dark.jpg</filename-dark>
      <options>zoom</options>
      <shade_type>solid</shade_type>
      <pcolor>#000000</pcolor>
      <scolor>#000000</scolor>
    </wallpaper>
  </wallpapers>
  ```
- Keep the XML in sync on add, rename, replace image, toggle and remove
- `Library::sync_gnome_properties()` rebuilds every `duality-*.xml` from the manifests: it writes missing files, rewrites stale ones and deletes orphans. It runs at app startup.

## Out of scope
- Writing to system folders (`/usr/share/...`)

## Design notes
- `src/core/gnome_props.rs` renders the XML. Escape names properly (`&`, `<`, quotes), using `quick-xml` or careful manual escaping.
- The `duality-` file prefix marks which files Duality owns. Never touch other files in that folder.
- GNOME Settings rereads the folder when its Background page opens. Reopening the page should be enough, with no logout needed. Confirm this on GNOME 51 during implementation.
- Paths in the XML are absolute. If the user's home directory moves, the startup sync fixes them.

## Tasks
- [ ] Add the XML renderer, with snapshot tests and an escaping test (a name like `Rock & Roll <3`)
- [ ] Add the sync function, with a test that deletes orphans but never touches non-`duality-` files
- [ ] Call it after every library mutation and at startup

## Acceptance criteria
- Turn the switch on, open Settings › Appearance, and the pair is listed with its light/dark thumbnail. Selecting it there changes the wallpaper.
- Turn the switch off, reopen the Settings page, and the pair is gone
- Deleting a pair removes its XML file
- Manually deleting `duality-*.xml` files and restarting Duality brings them back

## Decisions
- **Show in GNOME Settings** is on by default for new pairs, in both the GUI and the CLI. `duality add --no-settings` opts out.
