# 04 · Library gallery

## Goal
The main window shows all saved pairs in a grid. Each pair can be applied or deleted, and the currently applied one has an **Applied** badge. The library is still there after restarting the app.

## Depends on
03

## Scope
- `PairObject`, a GObject wrapper around `Pair`, kept in a `gio::ListStore`
- A `gtk::GridView` of pair cards:
  - a thumbnail split diagonally between the light and dark images (see `docs/screenshots/library-light.png`)
  - the name below
  - an **Applied** badge, or sun/moon icons
- Selecting a card shows a simple side pane with **Apply** and **Delete**. The full details pane arrives in stage 05.
- Delete asks for confirmation with `adw::AlertDialog`
- The empty state from stage 01 shows when the library is empty
- The temporary stage-02 slot UI moves behind a **New Pair** header button, as a plain dialog for now
- The Applied badge stays correct when the wallpaper is changed outside Duality, by listening to `org.gnome.desktop.background` `changed`

## Out of scope
- Polished New Pair dialog, previews and renaming (stage 05)
- Drag and drop (stage 06)

## Design notes
- Thumbnails: decode at about 400 px wide off the main thread with `gio::spawn_blocking` and `gdk_pixbuf::Pixbuf::from_file_at_scale`, then turn them into a `gdk::Texture`. Cache them in memory, keyed by pair ID.
- Diagonal split: an `gtk::Overlay` holding two `gtk::Picture`s, with the dark one clipped in a custom `snapshot` (`push_clip` with a path), or one `gtk::DrawingArea` that draws both textures.
- Layout: `adw::OverlaySplitView`, with the gallery as content and the pane as sidebar on the right.
- Deleting the applied pair warns: "This pair is your current wallpaper. Deleting it will leave GNOME pointing at missing files." It offers **Cancel** or **Delete Anyway**.

## Interfaces (pinned for implementation)
All new code is in the binary's `src/ui/`. Core is unchanged except where a task says otherwise.

**`src/ui/pair_object.rs` (new):** `PairObject`, a GObject subclass.
```rust
// properties (glib::Properties): id: String (read-only), name: String (read-only), applied: bool (read/write, notifies)
impl PairObject {
    pub fn new(pair: duality::core::library::Pair, applied: bool) -> Self;
    pub fn pair(&self) -> Pair;              // clone of the wrapped Pair
}
```

**`src/ui/thumbnail.rs` (new):**
- `SplitThumbnail` is a `gtk::Widget` subclass with `set_textures(&self, light: Option<&gdk::Texture>, dark: Option<&gdk::Texture>)`.
- Its `snapshot` draws the light texture covering the whole widget (cover: scale to fill, center crop). It then draws the dark texture, also as cover, clipped to the lower-right triangle below the diagonal from the bottom-left corner to the top-right corner. The clip uses `snapshot.push_fill(&path, gsk::FillRule::Winding)` with a `gsk::PathBuilder` triangle, then `pop()`.
- With no textures, it draws nothing, and the card's CSS background shows through.
- `ThumbnailCache` is cheap to clone (`Rc<RefCell<HashMap<String, (gdk::Texture, gdk::Texture)>>>`). It provides:
  - `get(&self, id) -> Option<(Texture, Texture)>`;
  - `async fn load(&self, pair: &Pair) -> Result<(Texture, Texture), String>`, which decodes both images in `gio::spawn_blocking` with `gdk_pixbuf::Pixbuf::from_file_at_scale(path, 400, -1, true)`, turns the pixbuf into plain bytes inside the worker, builds a `gdk::MemoryTexture` on the main thread, and caches the result;
  - `remove(&self, id)`.

**`src/ui/pair_card.rs` (new):** `PairCard`, a `gtk::Box` subclass with a template `data/resources/ui/pair-card.ui`.
- It's vertical, with the `SplitThumbnail` at 200×112 inside a `card` frame with `overflow: hidden`.
- An "Applied" pill (a `gtk::Label` with the CSS classes `osd` and `pill`) is overlaid top-right and visible only when applied.
- A name label is below, ellipsized.
- `bind(&self, obj: &PairObject, cache: &ThumbnailCache)` and `unbind(&self)`. Binding binds the badge's visibility to `applied`, sets the name, and shows cached textures or starts `load`. When the load finishes, it applies the textures only if the card is still bound to the same ID.

**`src/ui/new_pair_dialog.rs` (new) and `data/resources/ui/new-pair-dialog.ui` (new):**
- `NewPairDialog` is an `adw::Dialog` subclass titled "New Pair". It receives the Light/Dark slots, previews, file dialogs and the Apply button that are currently in `window.ui`/`window.rs`, moved as they are, with the same behaviour and the review fixes from S02/S03.
- On successful add and apply, it emits the signal `pair-added(id: String)` and closes itself. Errors are toasts on the parent window, through `DualityWindow::toast`.

**Window (`window.ui`, `window.rs`):**
- Header bar: a **New Pair** button at the start (`list-add-symbolic`, tooltip "New Pair") that opens `NewPairDialog`. The primary menu stays at the end.
- Content inside the toast overlay is an `adw::OverlaySplitView`:
  - `sidebar-position` is end, and `show-sidebar` is true only while an item is selected;
  - its content is a `gtk::Stack` with the page "empty" (the original "No wallpaper pairs yet" status page from S01) and the page "gallery" (a `gtk::ScrolledWindow` holding a `gtk::GridView`);
  - its sidebar is a pane with the name (title-2), an **Apply** button (`suggested-action`) and a **Delete** button (`destructive-action`).
- Model: `gio::ListStore<PairObject>` inside a `gtk::SingleSelection` with `autoselect` false and `can-unselect` true. A `SignalListItemFactory` creates `PairCard`s.
- The window holds `library: Library` (opened once at construction on `glib::user_data_dir().join("duality")`; if that fails, show a toast and an empty store), `store`, `cache`, and `background: Option<gio::Settings>` (only when the schema exists).
- `fn reload(&self)` rebuilds the store from `library.list()` (already newest first), computes `applied` for each pair, and shows the "empty" or "gallery" page. `fn refresh_applied(&self)` only updates each `PairObject`'s `applied`.
- **Applied:** read `GSettingsBackend::new()?.current()`. A pair is applied when both its `light_path()` and its `dark_path()` equal the current pair of paths. Any error means none is applied.

## Design decisions
| Decision | Chosen | Rejected | Why |
|---|---|---|---|
| Library lifetime | One `Library` held by the window. The worker thread in the New Pair dialog still opens its own `Library` for the copy. | Opening one per action | S04 is the long-lived model. `Library` is cheap to open. |
| Diagonal thumbnail | A custom widget using `snapshot` + `push_fill` with a triangle path (GTK ≥ 4.14) | An overlay of two Pictures, or Cairo drawing | One widget and the GPU path. `gtk::Picture` can't be clipped to a triangle. |
| Badge style | An "Applied" `osd pill` label | Sun/moon icons | The spec allows either. The label is clearer. |
| Detecting outside changes | `gio::Settings::connect_changed(None)` on the background schema calls `refresh_applied` | Polling | Event-driven. Also covers Duality's own Apply. |
| Delete confirmation | `adw::AlertDialog` with heading `Delete "{name}"?`, body "Its images will be removed from Duality's library.", and responses `cancel` / `delete` (destructive). For the applied pair, the body is the warning from Design notes and the delete label is "Delete Anyway". | — | HIG. Wording from the spec. |
| After Delete | `library.remove(id)`, then remove the item from the store, `cache.remove(id)`, clear the selection, and show the toast `"{name}" deleted`. Errors become toasts. | — | — |
| After pane Apply | `library.apply(id, &GSettingsBackend::new()?)`, then the toast `Wallpaper set to "{name}"`. The badge updates through `changed`. | — | — |
| After New Pair adds | `reload()`, then select the new ID | — | The new pair is visible and selected |

## Tasks
<!-- Tier: haiku | sonnet | opus -->
1. [x] **PairObject and model** — tier: sonnet — files: `src/ui/pair_object.rs` (new), `src/ui/mod.rs`, `src/ui/window.rs` — uses: Interfaces (PairObject, Window: library, store, reload, Applied) — done when `PairObject` exists and the window holds `library`, `store` and `reload()`, which fills the store at construction (no grid UI yet; the existing slot UI stays), build, clippy and tests pass, and `timeout 4 cargo run` shows no GTK warnings.
2. [x] **Split thumbnail and cache** — tier: sonnet — files: `src/ui/thumbnail.rs` (new), `src/ui/mod.rs` — uses: Interfaces (thumbnail.rs) — done when `SplitThumbnail` and `ThumbnailCache` compile as specified, build and clippy pass, and a throwaway example (deleted afterwards) confirms that `load` returns textures about 400 px wide for a real JPEG and PNG.
3. [x] **New Pair dialog** — tier: sonnet — files: `src/ui/new_pair_dialog.rs` (new), `data/resources/ui/new-pair-dialog.ui` (new), `data/resources/resources.gresource.xml`, `window.ui`, `window.rs`, `src/ui/mod.rs` — uses: Interfaces (new_pair_dialog, Window header), Design decisions (After New Pair adds) — done when:
   - the slots UI lives in the dialog and is opened by the header button;
   - the window content is the "empty" status page for now;
   - `pair-added` triggers `reload()`;
   - build, clippy and tests pass, with no GTK warnings.
4. [x] **Cards and gallery** — tier: sonnet — files: `src/ui/pair_card.rs` (new), `data/resources/ui/pair-card.ui` (new), `resources.gresource.xml`, `window.ui`, `window.rs` — uses: Interfaces (PairCard, Window content), Design decisions (Badge style) — done when the GridView shows a card per pair, the "empty" and "gallery" pages switch with the store size, build and clippy pass, and there are no GTK warnings.
5. [x] **Side pane, Apply and Delete** — tier: sonnet — files: `window.ui`, `window.rs` — uses: Interfaces (Window), Design decisions (Delete confirmation, After Delete, After pane Apply) — done when the pane shows for the selected pair, Apply and Delete work as specified, and build and clippy pass.
6. [x] **Watch GSettings** — tier: haiku — files: `window.rs` — uses: Interfaces (Window: background, refresh_applied), Design decisions (Detecting outside changes) — done when:
   - the window keeps `background` alive;
   - `connect_changed(None)` calls `refresh_applied`;
   - `reload()` still sets the initial state;
   - build and clippy pass.

## Acceptance criteria
- [x] Add 3 pairs, restart the app, and all 3 are shown
- [x] Applying pair B moves the badge to B. Changing the wallpaper in GNOME Settings to a stock image removes the badge.
- [x] Deleting a pair removes it from disk and from the grid
- [x] Scrolling stays smooth with 50 pairs, because thumbnails load asynchronously

## Decisions
- The gallery is sorted by date added, newest first.

## Changelog
- 2026-12-03: review fixes:
  - New Pair emits `pair-added` and closes as soon as the add succeeds, and any apply error becomes a toast, so there are no lost or duplicate pairs;
  - concurrent thumbnail loads for the same pair share one decode;
  - `ThumbnailCache::remove` stops an in-flight load from re-caching a deleted pair;
  - light and dark decode in parallel, because `spawn_blocking` is started eagerly;
  - the window reads both background keys once so GSettings emits `changed`.
- 2026-12-03: found by hand:
  - the pane's Apply button is insensitive while the selected pair is the applied one, through an inverted `applied` → `sensitive` binding;
  - the pane uses the window background color (`data/resources/style.css`, the `.duality-pane` class).
- 2026-12-03: found by hand, visual polish:
  - the side pane and its split-view node use the window background, with no separator;
  - the gallery has 12 px margins, 12 px rounded corners and inner padding.

  Naming on add and renaming were requested and stay in S05, as planned.
