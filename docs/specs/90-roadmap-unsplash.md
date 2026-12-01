# 90 · Roadmap: Unsplash integration

> Status: **not scheduled**. This spec records the idea so the v1 design doesn't block it.

## Goal
Search Unsplash from inside Duality, preview photos, and build a light/dark pair from two of them (or one photo plus a local file) without leaving the app.

## Depends on
v1.0 (stage 11)

## Sketch
- **API**: the Unsplash API (`/search/photos`, `/photos/:id/download`). It needs an access key.
  - Option A: the user pastes their own key in Preferences, stored with libsecret (`oo7` crate)
  - Option B: a bundled key. Unsplash's rate limits and terms make this risky for a distributed app.
- **Terms compliance**: show the photographer's name and link, and call the download endpoint when an image is used, as Unsplash's API guidelines require. Store the attribution in the manifest:
  ```json
  "light": { "file": "light.jpg", "source": { "provider": "unsplash", "id": "…", "author": "…", "url": "…" } }
  ```
  This needs a manifest `version` bump with a migration in core.
- **UI**: a "Browse Unsplash" page, either an `adw::ViewStack` tab next to the Library or an action in New Pair, showing a grid of results. Clicking a photo sends it to the Light or Dark slot.
- **Smart pairing (optional)**: suggest dark candidates by searching the same query plus "night", or by looking at average brightness.
- **Offline**: once downloaded, images belong to the pair like local files. Nothing depends on the network afterwards.

## Design hooks to keep in v1
- The manifest is versioned (stage 03)
- Image intake goes through one core function (`core::images`, stage 06), so remote sources can plug in
- The New Pair slot API takes a file path, so a downloaded temporary file fits in

## Open questions (for when this is scheduled)
- Option A or B for the API key?
- Should downloads use the full resolution, or one matching the monitor size?
