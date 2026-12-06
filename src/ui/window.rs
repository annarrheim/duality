//! The main application window.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use adw::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gdk, gio, glib};

use duality::core::crop::{self, Rect};
use duality::core::images;
use duality::core::library::{CropMode, ImageEntry, Library, LibraryError, Pair, Variant};
use duality::core::wallpaper::{GSettingsBackend, WallpaperBackend};

use super::crop_dialog::CropDialog;
use super::crop_support::{Pixels, screen_ratio};
use super::mini_desktop::MiniDesktop;
use super::new_pair_dialog::NewPairDialog;
use super::pair_card::PairCard;
use super::pair_object::PairObject;
use super::thumbnail::ThumbnailCache;

mod imp {
    use std::cell::{Cell, OnceCell, RefCell};
    use std::collections::HashSet;

    use adw::prelude::*;
    use adw::subclass::prelude::*;
    use gtk::{gio, glib};

    use duality::core::library::Library;
    use duality::core::wallpaper::BACKGROUND_SCHEMA;

    use super::{MiniDesktop, NewPairDialog, PairCard, PairObject, ThumbnailCache, Variant};

    #[derive(gtk::CompositeTemplate)]
    #[template(resource = "/io/github/annarrheim/Duality/ui/window.ui")]
    pub struct DualityWindow {
        #[template_child]
        pub toast_overlay: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        pub stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub search_bar: TemplateChild<gtk::SearchBar>,
        #[template_child]
        pub search_entry: TemplateChild<gtk::SearchEntry>,
        #[template_child]
        pub grid_view: TemplateChild<gtk::GridView>,
        #[template_child]
        pub split_view: TemplateChild<adw::OverlaySplitView>,
        #[template_child]
        pub name_label: TemplateChild<gtk::EditableLabel>,
        #[template_child]
        pub subtitle_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub light_preview: TemplateChild<MiniDesktop>,
        #[template_child]
        pub dark_preview: TemplateChild<MiniDesktop>,
        #[template_child]
        pub light_caption: TemplateChild<gtk::Label>,
        #[template_child]
        pub dark_caption: TemplateChild<gtk::Label>,
        #[template_child]
        pub settings_row: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub replace_light_row: TemplateChild<adw::ActionRow>,
        #[template_child]
        pub replace_dark_row: TemplateChild<adw::ActionRow>,
        #[template_child]
        pub crop_light_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub crop_dark_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub missing_light_icon: TemplateChild<gtk::Image>,
        #[template_child]
        pub missing_dark_icon: TemplateChild<gtk::Image>,
        /// Whether the (light, dark) image file of the shown pair is missing.
        pub missing: Cell<(bool, bool)>,
        #[template_child]
        pub apply_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub apply_icon: TemplateChild<gtk::Image>,
        #[template_child]
        pub apply_label: TemplateChild<gtk::Label>,
        pub selection: OnceCell<gtk::SingleSelection>,
        pub filter: gtk::StringFilter,
        pub cache: ThumbnailCache,
        pub library: OnceCell<Library>,
        pub store: gio::ListStore,
        /// Kept alive so the `changed` signal keeps firing.
        pub background: RefCell<Option<gio::Settings>>,
        /// Keeps the Apply button in sync with the selected pair's `applied` state.
        pub apply_handler: RefCell<Option<(PairObject, glib::SignalHandlerId)>>,
        /// True while `update_pane` sets widget values, so handlers ignore them.
        pub updating_pane: Cell<bool>,
        pub snap_alert_shown: Cell<bool>,
        pub editing_object: RefCell<Option<PairObject>>,
        /// Ids of pairs with a replace running, or a crop being decoded or chosen.
        pub replacing: RefCell<HashSet<String>>,
        /// The variant whose crop is running for a busy pair (shows a spinner).
        pub crop_variants: RefCell<std::collections::HashMap<String, Variant>>,
        /// The New Pair dialog this window has open, if any.
        pub new_pair_dialog: RefCell<glib::WeakRef<NewPairDialog>>,
        /// The delete waiting for its Undo toast to expire.
        pub pending_delete: RefCell<Option<super::PendingDelete>>,
        /// Remembered window state; `None` when the schema isn't installed.
        pub state: OnceCell<gio::Settings>,
    }

    impl Default for DualityWindow {
        fn default() -> Self {
            Self {
                toast_overlay: TemplateChild::default(),
                stack: TemplateChild::default(),
                search_bar: TemplateChild::default(),
                search_entry: TemplateChild::default(),
                grid_view: TemplateChild::default(),
                split_view: TemplateChild::default(),
                name_label: TemplateChild::default(),
                subtitle_label: TemplateChild::default(),
                light_preview: TemplateChild::default(),
                dark_preview: TemplateChild::default(),
                light_caption: TemplateChild::default(),
                dark_caption: TemplateChild::default(),
                settings_row: TemplateChild::default(),
                replace_light_row: TemplateChild::default(),
                replace_dark_row: TemplateChild::default(),
                crop_light_button: TemplateChild::default(),
                crop_dark_button: TemplateChild::default(),
                missing_light_icon: TemplateChild::default(),
                missing_dark_icon: TemplateChild::default(),
                missing: Cell::new((false, false)),
                apply_button: TemplateChild::default(),
                apply_icon: TemplateChild::default(),
                apply_label: TemplateChild::default(),
                selection: OnceCell::new(),
                filter: gtk::StringFilter::builder()
                    .match_mode(gtk::StringFilterMatchMode::Substring)
                    .ignore_case(true)
                    .expression(gtk::PropertyExpression::new(
                        super::PairObject::static_type(),
                        None::<gtk::Expression>,
                        "name",
                    ))
                    .build(),
                cache: ThumbnailCache::new(),
                library: OnceCell::new(),
                store: gio::ListStore::new::<super::PairObject>(),
                background: RefCell::new(None),
                apply_handler: RefCell::new(None),
                updating_pane: Cell::new(false),
                snap_alert_shown: Cell::new(false),
                editing_object: RefCell::new(None),
                replacing: RefCell::new(HashSet::new()),
                crop_variants: RefCell::new(std::collections::HashMap::new()),
                new_pair_dialog: RefCell::new(glib::WeakRef::new()),
                pending_delete: RefCell::new(None),
                state: OnceCell::new(),
            }
        }
    }

    #[gtk::template_callbacks]
    impl DualityWindow {
        #[template_callback]
        fn on_new_pair(&self) {
            self.obj().show_new_pair_dialog();
        }

        #[template_callback]
        fn on_rename_clicked(&self) {
            self.name_label.start_editing();
        }

        #[template_callback]
        fn on_apply(&self) {
            self.obj().apply_selected();
        }

        #[template_callback]
        fn on_delete(&self) {
            self.obj().delete_selected();
        }

        #[template_callback]
        fn on_crop_light(&self) {
            self.obj().crop_selected(Variant::Light);
        }

        #[template_callback]
        fn on_crop_dark(&self) {
            self.obj().crop_selected(Variant::Dark);
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for DualityWindow {
        const NAME: &'static str = "DualityWindow";
        type Type = super::DualityWindow;
        type ParentType = adw::ApplicationWindow;

        fn class_init(klass: &mut Self::Class) {
            MiniDesktop::ensure_type();
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for DualityWindow {
        #[allow(clippy::too_many_lines)] // one-time widget wiring
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            let filtered =
                gtk::FilterListModel::new(Some(self.store.clone()), Some(self.filter.clone()));
            let selection = gtk::SingleSelection::new(Some(filtered));
            selection.set_autoselect(false);
            selection.set_can_unselect(true);
            let factory = gtk::SignalListItemFactory::new();
            factory.connect_setup(|_, item| {
                if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
                    item.set_child(Some(&PairCard::new()));
                }
            });
            let cache = self.cache.clone();
            factory.connect_bind(move |_, item| {
                let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
                    return;
                };
                if let (Some(card), Some(pair)) = (
                    item.child().and_downcast::<PairCard>(),
                    item.item().and_downcast::<PairObject>(),
                ) {
                    card.bind(&pair, &cache);
                }
            });
            factory.connect_unbind(|_, item| {
                if let Some(card) = item
                    .downcast_ref::<gtk::ListItem>()
                    .and_then(gtk::prelude::ListItemExt::child)
                    .and_downcast::<PairCard>()
                {
                    card.unbind();
                }
            });
            let window = obj.downgrade();
            selection.connect_selected_item_notify(move |_| {
                if let Some(window) = window.upgrade() {
                    window.update_pane();
                    window.save_selected_pair();
                }
            });
            if let Some(state) = super::state_settings() {
                obj.set_default_size(state.int("window-width"), state.int("window-height"));
                if state.boolean("is-maximized") {
                    obj.maximize();
                }
                let _ = self.state.set(state);
            }
            obj.setup_search();
            obj.setup_actions();
            obj.connect_close_request(|window| {
                window.save_window_state();
                window.finalize_delete();
                glib::Propagation::Proceed
            });
            self.name_label.set_editable(true);
            super::ellipsize_labels(&*self.name_label);
            self.name_label.connect_editing_notify(glib::clone!(
                #[weak(rename_to = window)]
                obj,
                move |label| {
                    if label.is_editing() {
                        let shown = window
                            .imp()
                            .apply_handler
                            .borrow()
                            .as_ref()
                            .map(|(o, _)| o.clone());
                        window.imp().editing_object.replace(shown);
                    } else {
                        window.commit_rename();
                    }
                }
            ));
            self.settings_row.connect_active_notify(glib::clone!(
                #[weak(rename_to = window)]
                obj,
                move |_| window.commit_show_in_settings()
            ));
            self.replace_light_row.connect_activated(glib::clone!(
                #[weak(rename_to = window)]
                obj,
                move |_| window.replace_selected(Variant::Light)
            ));
            self.replace_dark_row.connect_activated(glib::clone!(
                #[weak(rename_to = window)]
                obj,
                move |_| window.replace_selected(Variant::Dark)
            ));
            self.grid_view.set_model(Some(&selection));
            // The GridView handles Return itself and emits activate.
            self.grid_view.connect_activate(glib::clone!(
                #[weak(rename_to = window)]
                obj,
                move |_, _| window.apply_selected()
            ));
            let shortcuts = gtk::ShortcutController::new();
            shortcuts.set_scope(gtk::ShortcutScope::Local);
            shortcuts.add_shortcut(gtk::Shortcut::new(
                gtk::ShortcutTrigger::parse_string("Delete"),
                Some(gtk::NamedAction::new("win.delete")),
            ));
            self.grid_view.add_controller(shortcuts);
            let _ = self.selection.set(selection);
            self.grid_view.set_factory(Some(&factory));
            // gio::Settings::new aborts when the schema is missing, so check first.
            let schema = gio::SettingsSchemaSource::default()
                .and_then(|source| source.lookup(BACKGROUND_SCHEMA, true));
            if schema.is_some() {
                let background = gio::Settings::new(BACKGROUND_SCHEMA);
                background.connect_changed(
                    None,
                    glib::clone!(
                        #[weak(rename_to = window)]
                        obj,
                        move |_, _| window.refresh_applied()
                    ),
                );
                // GSettings only emits `changed` for keys that were read at least once.
                let _ = background.string("picture-uri");
                let _ = background.string("picture-uri-dark");
                self.background.replace(Some(background));
            }
            match super::open_library() {
                Ok(library) => {
                    let _ = self.library.set(library);
                    obj.reload();
                    if let Some(id) = self.state.get().map(|s| s.string("selected-pair"))
                        && !id.is_empty()
                    {
                        obj.select_id(&id);
                    }
                    obj.sync_settings();
                }
                Err(err) => {
                    if !obj.explain_snap_access(&err) {
                        obj.toast(&err.to_string());
                    }
                }
            }
        }
    }
    impl WidgetImpl for DualityWindow {}
    impl WindowImpl for DualityWindow {}
    impl ApplicationWindowImpl for DualityWindow {}
    impl AdwApplicationWindowImpl for DualityWindow {}
}

/// A delete that is waiting for its Undo toast to expire.
pub struct PendingDelete {
    object: PairObject,
    position: u32,
    toast: adw::Toast,
}

glib::wrapper! {
    pub struct DualityWindow(ObjectSubclass<imp::DualityWindow>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible, gtk::Buildable,
            gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

/// Where the new image of a replace comes from.
enum ReplaceSource {
    /// A file the user chose.
    File(PathBuf),
    /// A crop of the image the crop dialog opens (the kept original, else
    /// the stored image), in its oriented pixels. `keep_original` keeps the
    /// uncropped image so a later crop can start from it.
    Crop { rect: Rect, keep_original: bool },
    /// Puts the kept original back in place of the cropped image.
    Restore,
}

/// The stored image entry of `variant`.
fn image_entry(pair: &Pair, variant: Variant) -> &ImageEntry {
    match variant {
        Variant::Light => &pair.manifest.light,
        Variant::Dark => &pair.manifest.dark,
    }
}

/// Makes the display label inside `widget` (an `EditableLabel`) end in `…`
/// when the text is wider than its `max-width-chars`, so a long name can't
/// widen the details pane.
fn ellipsize_labels(widget: &impl IsA<gtk::Widget>) {
    let mut child = widget.first_child();
    while let Some(w) = child {
        if let Some(label) = w.downcast_ref::<gtk::Label>() {
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        }
        ellipsize_labels(&w);
        child = w.next_sibling();
    }
}

/// Shows a spinner in a details-pane crop button, or restores its icon.
fn set_crop_spinner(button: &gtk::Button, spinning: bool) {
    let has_spinner = button.child().is_some_and(|c| c.is::<adw::Spinner>());
    if spinning && !has_spinner {
        let spinner = adw::Spinner::new();
        spinner.set_size_request(16, 16);
        button.set_child(Some(&spinner));
    } else if !spinning && has_spinner {
        button.set_icon_name("edit-cut-symbolic");
    }
}

/// Replaces the stored image of `variant` with the crop to `rect` of its
/// kept original (else of the stored image), keeping the stem of its
/// original name. The temporary folder is always removed.
fn replace_cropped(
    library: &Library,
    id: &str,
    variant: Variant,
    rect: Rect,
    keep_original: bool,
) -> Result<Pair, String> {
    let pair = library.get(id).map_err(|e| e.to_string())?;
    let entry = image_entry(&pair, variant);
    let source = pair.crop_source_path(variant);
    let mode = if keep_original {
        CropMode::KeepOriginal(rect.into())
    } else {
        CropMode::DiscardOriginal
    };
    let stem = Path::new(&entry.original_name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| variant.as_str().to_owned());
    let template = glib::tmp_dir().join("duality-crop-XXXXXX");
    let tmp = glib::mkdtemp(&template).ok_or_else(|| {
        format!(
            "Couldn't create a temporary folder in {}",
            glib::tmp_dir().display()
        )
    })?;
    let result = crop::crop_to_file_as(&source, rect, &tmp, &stem)
        .map_err(|e| e.to_string())
        .and_then(|cropped| {
            library
                .replace_with_crop(id, variant, &cropped, mode)
                .map_err(|e| e.to_string())
        });
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

/// The (light, dark) wallpaper paths GNOME currently uses.
/// Any error reading them means none is applied.
const STATE_SCHEMA: &str = "io.github.annarrheim.Duality";

fn state_settings() -> Option<gio::Settings> {
    let schema =
        gio::SettingsSchemaSource::default().and_then(|source| source.lookup(STATE_SCHEMA, true));
    #[cfg(debug_assertions)]
    let schema = schema.or_else(|| {
        gio::SettingsSchemaSource::from_directory(
            env!("OUT_DIR"),
            gio::SettingsSchemaSource::default().as_ref(),
            false,
        )
        .ok()
        .and_then(|source| source.lookup(STATE_SCHEMA, false))
    });
    // gio::Settings::new aborts when the schema is missing, so build from the looked-up schema.
    schema.map(|schema| gio::Settings::new_full(&schema, None::<&gio::SettingsBackend>, None))
}

fn open_library() -> Result<Library, duality::core::library::LibraryError> {
    Library::open(super::paths::library_root())
        .map(|library| library.with_gnome_properties(super::paths::gnome_properties_dir()))
}

fn current_wallpaper() -> (Option<PathBuf>, Option<PathBuf>) {
    GSettingsBackend::new()
        .and_then(|backend| backend.current())
        .unwrap_or((None, None))
}

/// Whether both of the pair's images are the current wallpaper.
fn is_applied(pair: &Pair, light: Option<&Path>, dark: Option<&Path>) -> bool {
    light.is_some()
        && dark.is_some()
        && light == Some(pair.light_path().as_path())
        && dark == Some(pair.dark_path().as_path())
}

/// `"Added {date} \u{b7} 2 images \u{b7} {size}"`, leaving out the date if it can't be formatted.
fn subtitle(pair: &Pair) -> String {
    let date = glib::DateTime::from_unix_local(pair.manifest.created.as_second())
        .and_then(|date| date.format("%e %b %Y"))
        .map(|date| date.trim().to_owned())
        .ok();
    let size = glib::format_size(pair.disk_size().unwrap_or(0));
    match date {
        Some(date) => format!("Added {date} \u{b7} 2 images \u{b7} {size}"),
        None => format!("2 images \u{b7} {size}"),
    }
}

impl DualityWindow {
    pub fn new(app: &adw::Application) -> Self {
        glib::Object::builder().property("application", app).build()
    }

    fn setup_search(&self) {
        let imp = self.imp();
        imp.search_bar.set_key_capture_widget(Some(self));
        imp.search_bar.connect_entry(&*imp.search_entry);
        imp.search_entry.connect_search_changed(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |entry| window.imp().filter.set_search(Some(&entry.text()))
        ));
        imp.search_bar
            .connect_search_mode_enabled_notify(glib::clone!(
                #[weak(rename_to = window)]
                self,
                move |bar| {
                    if !bar.is_search_mode() {
                        window.imp().search_entry.set_text("");
                    }
                }
            ));
    }

    fn setup_actions(&self) {
        self.connect_focus_widget_notify(Self::update_text_actions);
        let new_pair = gio::ActionEntry::builder("new-pair")
            .activate(|window: &Self, _, _| {
                window.show_new_pair_dialog();
            })
            .build();
        let search = gio::ActionEntry::builder("search")
            .activate(|window: &Self, _, _| {
                let bar = &window.imp().search_bar;
                bar.set_search_mode(!bar.is_search_mode());
            })
            .build();
        let apply = gio::ActionEntry::builder("apply")
            .activate(|window: &Self, _, _| window.apply_selected())
            .build();
        let delete = gio::ActionEntry::builder("delete")
            .activate(|window: &Self, _, _| window.delete_selected())
            .build();
        let remove_pair = gio::ActionEntry::builder("remove-pair")
            .parameter_type(Some(glib::VariantTy::STRING))
            .activate(|window: &Self, _, param| {
                let Some(id) = param.and_then(glib::Variant::get::<String>) else {
                    return;
                };
                let found = (0..window.imp().store.n_items())
                    .filter_map(|i| window.imp().store.item(i).and_downcast::<PairObject>())
                    .find(|item| item.id() == id);
                if let Some(pair) = found {
                    window.delete_pair_object(&pair);
                }
            })
            .build();
        self.add_action_entries([new_pair, search, apply, delete, remove_pair]);
    }

    /// Enter and Delete belong to a focused text field, so the actions are off meanwhile.
    fn update_text_actions(&self) {
        let mut widget = gtk::prelude::GtkWindowExt::focus(self);
        let mut typing = false;
        while let Some(w) = widget {
            if w.is::<gtk::Editable>() {
                typing = true;
                break;
            }
            widget = w.parent();
        }
        for name in ["apply", "delete"] {
            if let Some(action) = self.lookup_action(name).and_downcast::<gio::SimpleAction>() {
                action.set_enabled(!typing);
            }
        }
    }

    /// Creates and presents the New Pair dialog, as the + button does,
    /// or returns the one that is already open.
    fn show_new_pair_dialog(&self) -> NewPairDialog {
        if let Some(open) = self.imp().new_pair_dialog.borrow().upgrade() {
            return open;
        }
        let dialog = NewPairDialog::new(self);
        let target = self.clone();
        dialog.connect_pair_added(move |_, id| {
            target.reload();
            target.select_id(id);
            target.sync_settings();
        });
        let window = self.downgrade();
        dialog.connect_closed(move |_| {
            if let Some(window) = window.upgrade() {
                window.imp().new_pair_dialog.borrow().set(None);
            }
        });
        self.imp().new_pair_dialog.borrow().set(Some(&dialog));
        dialog.present(Some(self));
        dialog
    }

    /// Handles files passed by the desktop: opens the New Pair dialog prefilled with them.
    pub fn open_files(&self, files: &[gio::File]) {
        match files.len() {
            0 => return,
            1 | 2 => {}
            _ => {
                self.toast("Open one or two images");
                return;
            }
        }
        let paths: Option<Vec<PathBuf>> = files.iter().map(gio::File::path).collect();
        let Some(paths) = paths else {
            self.toast("Only local files are supported");
            return;
        };
        self.show_new_pair_dialog().prefill(paths);
    }

    /// Rebuilds the store from the library, newest first.
    pub fn reload(&self) {
        let imp = self.imp();
        imp.store.remove_all();
        imp.stack.set_visible_child_name("empty");
        let Some(library) = imp.library.get() else {
            return;
        };
        let pairs = match library.list() {
            Ok(pairs) => pairs,
            Err(err) => {
                self.toast(&err.to_string());
                return;
            }
        };
        let (light, dark) = current_wallpaper();
        let pending_id = imp
            .pending_delete
            .borrow()
            .as_ref()
            .map(|pending| pending.object.id());
        for pair in pairs {
            if pending_id.as_deref() == Some(pair.id()) {
                continue;
            }
            let applied = is_applied(&pair, light.as_deref(), dark.as_deref());
            imp.store.append(&PairObject::new(pair, applied));
        }
        self.update_page();
    }

    /// Re-checks which pairs match the current wallpaper after an outside change.
    fn refresh_applied(&self) {
        let imp = self.imp();
        let (light, dark) = current_wallpaper();
        for i in 0..imp.store.n_items() {
            if let Some(item) = imp.store.item(i).and_downcast::<PairObject>() {
                item.set_applied(is_applied(&item.pair(), light.as_deref(), dark.as_deref()));
            }
        }
    }

    fn update_page(&self) {
        let imp = self.imp();
        imp.stack
            .set_visible_child_name(if imp.store.n_items() > 0 {
                "gallery"
            } else {
                "empty"
            });
    }

    fn selected_pair(&self) -> Option<PairObject> {
        self.imp()
            .selection
            .get()?
            .selected_item()
            .and_downcast::<PairObject>()
    }

    fn update_pane(&self) {
        let imp = self.imp();
        imp.updating_pane.set(true);
        self.fill_pane();
        imp.updating_pane.set(false);
    }

    fn fill_pane(&self) {
        let imp = self.imp();
        let selected = self.selected_pair();
        if imp.name_label.is_editing() {
            // Apply the typed name to the pair it was typed for, never to the new one.
            imp.updating_pane.set(false);
            self.commit_rename();
            imp.updating_pane.set(true);
            imp.editing_object.replace(None);
            imp.name_label.stop_editing(false);
        }
        imp.split_view.set_show_sidebar(selected.is_some());
        if let Some((object, handler)) = imp.apply_handler.take() {
            object.disconnect(handler);
        }
        imp.light_preview.set_texture(None);
        imp.dark_preview.set_texture(None);
        imp.light_preview.set_missing(false);
        imp.dark_preview.set_missing(false);
        let Some(object) = selected else {
            imp.missing.set((false, false));
            imp.missing_light_icon.set_visible(false);
            imp.missing_dark_icon.set_visible(false);
            imp.name_label.set_text("");
            imp.subtitle_label.set_label("");
            imp.light_caption.set_label("");
            imp.dark_caption.set_label("");
            return;
        };
        let pair = object.pair();
        let missing = (!pair.light_path().is_file(), !pair.dark_path().is_file());
        imp.missing.set(missing);
        imp.missing_light_icon.set_visible(missing.0);
        imp.missing_dark_icon.set_visible(missing.1);
        imp.name_label.set_text(&object.name());
        imp.subtitle_label.set_label(&subtitle(&pair));
        imp.light_caption.set_label(&format!(
            "Light \u{b7} {}",
            pair.manifest.light.original_name
        ));
        imp.dark_caption
            .set_label(&format!("Dark \u{b7} {}", pair.manifest.dark.original_name));
        imp.settings_row.set_active(pair.manifest.show_in_settings);
        self.update_replace_rows(&object.id());
        self.update_apply_button(object.applied());
        let window = self.downgrade();
        let handler = object.connect_applied_notify(move |object| {
            if let Some(window) = window.upgrade() {
                window.update_apply_button(object.applied());
            }
        });
        imp.apply_handler.replace(Some((object, handler)));
        self.show_textures(&pair);
    }

    fn update_replace_rows(&self, id: &str) {
        let imp = self.imp();
        let idle = !imp.replacing.borrow().contains(id);
        imp.replace_light_row.set_sensitive(idle);
        imp.replace_dark_row.set_sensitive(idle);
        let (missing_light, missing_dark) = imp.missing.get();
        imp.crop_light_button.set_sensitive(idle && !missing_light);
        imp.crop_dark_button.set_sensitive(idle && !missing_dark);
        let busy = if idle {
            None
        } else {
            imp.crop_variants.borrow().get(id).copied()
        };
        set_crop_spinner(&imp.crop_light_button, busy == Some(Variant::Light));
        set_crop_spinner(&imp.crop_dark_button, busy == Some(Variant::Dark));
    }

    /// Marks the pair `id` as busy or idle and refreshes the rows if it is shown.
    fn set_replacing(&self, id: &str, busy: bool) {
        let imp = self.imp();
        if busy {
            imp.replacing.borrow_mut().insert(id.to_owned());
        } else {
            imp.replacing.borrow_mut().remove(id);
            imp.crop_variants.borrow_mut().remove(id);
        }
        if self.selected_pair().is_some_and(|pair| pair.id() == id) {
            self.update_replace_rows(id);
        }
    }

    fn commit_rename(&self) {
        let imp = self.imp();
        if imp.updating_pane.get() {
            return;
        }
        let target = imp.editing_object.take();
        let (Some(object), Some(library)) = (target, imp.library.get()) else {
            return;
        };
        let text = imp.name_label.text();
        let text = text.trim();
        if !text.is_empty() && text != object.name() {
            match library.rename(&object.id(), text) {
                Ok(pair) => {
                    imp.subtitle_label.set_label(&subtitle(&pair));
                    object.set_pair(pair);
                    imp.filter.changed(gtk::FilterChange::Different);
                    self.sync_settings();
                }
                Err(err) => self.toast(&err.to_string()),
            }
        }
        imp.name_label.set_text(&object.name());
    }

    fn commit_show_in_settings(&self) {
        let imp = self.imp();
        if imp.updating_pane.get() {
            return;
        }
        let (Some(object), Some(library)) = (self.selected_pair(), imp.library.get()) else {
            return;
        };
        let active = imp.settings_row.is_active();
        if active == object.pair().manifest.show_in_settings {
            return;
        }
        match library.set_show_in_settings(&object.id(), active) {
            Ok(pair) => {
                object.set_pair(pair);
                self.sync_settings();
            }
            Err(err) => {
                self.toast(&err.to_string());
                imp.updating_pane.set(true);
                imp.settings_row
                    .set_active(object.pair().manifest.show_in_settings);
                imp.updating_pane.set(false);
            }
        }
    }

    fn replace_selected(&self, variant: Variant) {
        let Some(object) = self.selected_pair() else {
            return;
        };
        let id = object.id();
        if self.imp().replacing.borrow().contains(&id) {
            return;
        }
        let window = self.clone();
        glib::spawn_future_local(async move {
            let title = match variant {
                Variant::Light => "Replace Light Image",
                Variant::Dark => "Replace Dark Image",
            };
            let filter = gtk::FileFilter::new();
            filter.add_mime_type("image/*");
            filter.set_name(Some("Images"));
            let filters = gio::ListStore::new::<gtk::FileFilter>();
            filters.append(&filter);
            let dialog = gtk::FileDialog::builder()
                .title(title)
                .filters(&filters)
                .default_filter(&filter)
                .build();
            let file = match dialog.open_future(Some(&window)).await {
                Ok(file) => file,
                Err(err) => {
                    if !err.matches(gtk::DialogError::Dismissed)
                        && !err.matches(gtk::DialogError::Cancelled)
                    {
                        window.toast(&err.to_string());
                    }
                    return;
                }
            };
            let Some(path) = file.path() else {
                window.toast("Only local files are supported");
                return;
            };
            window
                .run_replace(&object, variant, ReplaceSource::File(path))
                .await;
        });
    }

    /// Decodes the selected pair's kept original (else its stored image) off
    /// the main thread, then opens the crop dialog on it. The pair stays busy until the dialog
    /// closes without a crop, or the crop's replace ends.
    fn crop_selected(&self, variant: Variant) {
        let Some(object) = self.selected_pair() else {
            return;
        };
        let id = object.id();
        if self.imp().replacing.borrow().contains(&id) {
            return;
        }
        let pair = object.pair();
        let entry = image_entry(&pair, variant);
        let path = pair.crop_source_path(variant);
        let name = entry.original_name.clone();
        // The stored crop box, only when the original it applies to exists.
        let initial = pair
            .source_path(variant)
            .and_then(|_| pair.crop_box(variant))
            .map(Rect::from);
        if !path.is_file() {
            self.toast(&format!("{name} is missing"));
            return;
        }
        // Busy while decoding, so a double click opens one dialog.
        self.imp()
            .crop_variants
            .borrow_mut()
            .insert(id.clone(), variant);
        self.set_replacing(&id, true);
        let window = self.clone();
        glib::spawn_future_local(async move {
            let decoded = gio::spawn_blocking(move || {
                let pixels = Pixels::load(&path).ok()?;
                let texture = pixels.texture();
                Some((pixels.size(), texture))
            })
            .await;
            let Ok(Some((size, texture))) = decoded else {
                window.set_replacing(&id, false);
                window.toast(&format!("Couldn't open {name}"));
                return;
            };
            window.open_crop_dialog(&object, variant, size, &texture, initial);
        });
    }

    /// Opens the crop dialog for `object`'s `variant`, already marked busy.
    /// `initial` is the stored crop box when the image is a kept original.
    fn open_crop_dialog(
        &self,
        object: &PairObject,
        variant: Variant,
        (width, height): (i32, i32),
        texture: &gdk::Texture,
        initial: Option<Rect>,
    ) {
        let has_source = initial.is_some();
        let dialog = CropDialog::new(texture, screen_ratio(self), initial);
        let whole = Rect {
            x: 0,
            y: 0,
            w: width,
            h: height,
        };
        // Set once the replace owns the busy mark, so closing doesn't clear it.
        let handed_off = Rc::new(Cell::new(false));
        let window = self.downgrade();
        let target = object.clone();
        let handed = handed_off.clone();
        dialog.connect_cropped(move |_, rect, destructive| {
            let source = if rect != whole {
                ReplaceSource::Crop {
                    rect,
                    keep_original: !destructive,
                }
            } else if has_source {
                ReplaceSource::Restore
            } else {
                return; // Nothing to crop.
            };
            let Some(window) = window.upgrade() else {
                return;
            };
            handed.set(true);
            let object = target.clone();
            glib::spawn_future_local(async move {
                window.run_replace(&object, variant, source).await;
            });
        });
        let window = self.downgrade();
        let id = object.id();
        dialog.connect_closed(move |_| {
            if !handed_off.get()
                && let Some(window) = window.upgrade()
            {
                window.set_replacing(&id, false);
            }
        });
        dialog.present(Some(self));
    }

    async fn run_replace(&self, object: &PairObject, variant: Variant, source: ReplaceSource) {
        let imp = self.imp();
        let id = object.id();
        let was_applied = object.applied();
        imp.replacing.borrow_mut().insert(id.clone());
        if matches!(source, ReplaceSource::Crop { .. } | ReplaceSource::Restore) {
            imp.crop_variants.borrow_mut().insert(id.clone(), variant);
        }
        if self.selected_pair().as_ref() == Some(object) {
            self.update_replace_rows(&id);
        }
        let job_id = id.clone();
        let result = gio::spawn_blocking(move || match source {
            ReplaceSource::File(path) => {
                images::check(&path).map_err(|err| err.to_string())?;
                open_library()
                    .and_then(|library| library.replace_image(&job_id, variant, &path))
                    .map_err(|err| err.to_string())
            }
            ReplaceSource::Crop {
                rect,
                keep_original,
            } => open_library()
                .map_err(|err| err.to_string())
                .and_then(|library| {
                    replace_cropped(&library, &job_id, variant, rect, keep_original)
                }),
            ReplaceSource::Restore => open_library()
                .and_then(|library| library.restore_original(&job_id, variant))
                .map_err(|err| err.to_string()),
        })
        .await
        .unwrap_or_else(|_| Err("Replacing the image failed".to_owned()));
        imp.replacing.borrow_mut().remove(&id);
        imp.crop_variants.borrow_mut().remove(&id);
        if self.selected_pair().as_ref() == Some(object) {
            self.update_replace_rows(&id);
        }
        let pair = match result {
            Ok(pair) => pair,
            Err(err) => {
                self.toast(&err);
                return;
            }
        };
        imp.cache.remove(&id);
        object.set_pair(pair);
        self.sync_settings();
        if was_applied && let Some(library) = imp.library.get() {
            let applied = GSettingsBackend::new()
                .map_err(|err| err.to_string())
                .and_then(|backend| library.apply(&id, &backend).map_err(|err| err.to_string()));
            if let Err(err) = applied {
                self.toast(&err);
            }
        }
        if self.selected_pair().as_ref() == Some(object) {
            self.update_pane();
        }
        self.toast(&format!("\"{}\" updated", object.name()));
    }

    fn update_apply_button(&self, applied: bool) {
        let imp = self.imp();
        imp.apply_button.set_sensitive(!applied);
        imp.apply_label
            .set_label(if applied { "Applied" } else { "Apply" });
        imp.apply_icon.set_visible(applied);
    }

    /// Shows the pair's previews, loading them first when they are not cached.
    fn show_textures(&self, pair: &Pair) {
        let imp = self.imp();
        let Some(object) = self.selected_pair() else {
            return;
        };
        if let Some((light, dark)) = imp.cache.get(pair.id()) {
            imp.light_preview.set_texture(Some(&light));
            imp.dark_preview.set_texture(Some(&dark));
            imp.light_preview.set_missing(false);
            imp.dark_preview.set_missing(false);
            return;
        }
        let window = self.clone();
        let pair = pair.clone();
        glib::spawn_future_local(async move {
            let result = window.imp().cache.load_each(&pair).await;
            let still_selected = window.selected_pair().as_ref() == Some(&object) && {
                let now = object.pair();
                now.manifest.light.file == pair.manifest.light.file
                    && now.manifest.dark.file == pair.manifest.dark.file
            };
            if still_selected {
                let imp = window.imp();
                for (preview, texture) in [
                    (&imp.light_preview, result.0),
                    (&imp.dark_preview, result.1),
                ] {
                    if let Ok(texture) = texture {
                        preview.set_texture(Some(&texture));
                        preview.set_missing(false);
                    } else {
                        preview.set_texture(None);
                        preview.set_missing(true);
                    }
                }
            }
        });
    }

    fn save_window_state(&self) {
        let Some(state) = self.imp().state.get() else {
            return;
        };
        let maximized = self.is_maximized();
        let _ = state.set_boolean("is-maximized", maximized);
        if !maximized {
            let (width, height) = self.default_size();
            let _ = state.set_int("window-width", width);
            let _ = state.set_int("window-height", height);
        }
    }

    fn save_selected_pair(&self) {
        if let Some(state) = self.imp().state.get() {
            let id = self.selected_pair().map(|pair| pair.id());
            let _ = state.set_string("selected-pair", id.as_deref().unwrap_or(""));
        }
    }

    fn select_id(&self, id: &str) {
        let imp = self.imp();
        let Some(selection) = imp.selection.get() else {
            return;
        };
        let find = || {
            (0..selection.n_items()).find(|&i| {
                selection
                    .item(i)
                    .and_downcast::<PairObject>()
                    .is_some_and(|pair| pair.id() == id)
            })
        };
        let mut position = find();
        if position.is_none() {
            // A filter is hiding the pair, so show everything again.
            imp.search_bar.set_search_mode(false);
            imp.search_entry.set_text("");
            imp.filter.set_search(None);
            position = find();
        }
        if let Some(position) = position {
            selection.set_selected(position);
        }
    }

    fn apply_selected(&self) {
        let (Some(pair), Some(library)) = (self.selected_pair(), self.imp().library.get()) else {
            return;
        };
        let backend = match GSettingsBackend::new() {
            Ok(backend) => backend,
            Err(err) => {
                self.toast(&err.to_string());
                return;
            }
        };
        let old = backend.current_uris().ok();
        if let Err(err) = library.apply(&pair.id(), &backend) {
            if !self.explain_snap_access(&err) {
                self.toast(&err.to_string());
            }
            return;
        }
        let store = &self.imp().store;
        for i in 0..store.n_items() {
            if let Some(other) = store.item(i).and_downcast::<PairObject>() {
                other.set_applied(other == pair);
            }
        }
        let toast = adw::Toast::new(&format!("Wallpaper set to \"{}\"", pair.name()));
        if let Some((light, dark)) = old {
            toast.set_button_label(Some("Undo"));
            let window = self.clone();
            toast.connect_button_clicked(move |_| match backend.set_uris(&light, &dark) {
                Ok(()) => window.refresh_applied(),
                Err(err) => window.toast(&err.to_string()),
            });
        }
        self.imp().toast_overlay.add_toast(toast);
    }

    /// Hides the selected pair and offers Undo; the files go once the toast expires.
    fn delete_selected(&self) {
        if let Some(pair) = self.selected_pair() {
            self.delete_pair_object(&pair);
        }
    }

    /// Hides the given pair and offers Undo; the files go once the toast expires.
    fn delete_pair_object(&self, pair: &PairObject) {
        let pair = pair.clone();
        let imp = self.imp();
        // Only one pending delete at a time.
        self.finalize_delete();
        let Some(position) = imp.store.find(&pair) else {
            return;
        };
        if let Some(selection) = imp.selection.get()
            && selection.selected_item().as_ref() == Some(pair.upcast_ref::<glib::Object>())
        {
            selection.set_selected(gtk::INVALID_LIST_POSITION);
        }
        imp.store.remove(position);
        self.update_page();
        let toast = adw::Toast::builder()
            .title(format!("\"{}\" deleted", pair.name()))
            .button_label("Undo")
            .timeout(5)
            .build();
        toast.connect_button_clicked(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_| window.undo_delete()
        ));
        toast.connect_dismissed(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |toast| {
                let is_pending = window
                    .imp()
                    .pending_delete
                    .borrow()
                    .as_ref()
                    .is_some_and(|pending| &pending.toast == toast);
                if is_pending {
                    window.finalize_delete();
                }
            }
        ));
        imp.pending_delete.replace(Some(PendingDelete {
            object: pair,
            position,
            toast: toast.clone(),
        }));
        imp.toast_overlay.add_toast(toast);
    }

    /// Puts the pending delete back where it was and selects it.
    fn undo_delete(&self) {
        let imp = self.imp();
        let Some(pending) = imp.pending_delete.take() else {
            return;
        };
        let id = pending.object.id();
        let exists = (0..imp.store.n_items()).any(|i| {
            imp.store
                .item(i)
                .and_downcast::<PairObject>()
                .is_some_and(|other| other.id() == id)
        });
        if !exists {
            let position = pending.position.min(imp.store.n_items());
            imp.store.insert(position, &pending.object);
            self.update_page();
        }
        self.select_id(&id);
    }

    /// Removes the pending delete's files. Does nothing if none is pending.
    fn finalize_delete(&self) {
        let imp = self.imp();
        let Some(pending) = imp.pending_delete.take() else {
            return;
        };
        pending.toast.dismiss();
        let Some(library) = imp.library.get() else {
            return;
        };
        let id = pending.object.id();
        if let Err(err) = library.remove(&id)
            && !self.explain_snap_access(&err)
        {
            self.toast(&err.to_string());
        }
        imp.cache.remove(&id);
        // A partial remove may have changed what shows in Settings.
        self.sync_settings();
    }

    fn sync_settings(&self) {
        let Some(library) = self.imp().library.get() else {
            return;
        };
        if let Err(err) = library.sync_gnome_properties()
            && !self.explain_snap_access(&err)
        {
            self.toast(&format!("Couldn't update GNOME Settings: {err}"));
        }
    }

    /// Shows the snap-access alert once per run if `err` is a permission error
    /// inside a snap. Returns true only if it showed the alert now; if it was
    /// already shown, returns false so callers show their usual toast.
    fn explain_snap_access(&self, err: &LibraryError) -> bool {
        if !err.is_permission_denied()
            || !err
                .io_path()
                .is_some_and(|p| p.starts_with(super::paths::gnome_properties_dir()))
        {
            return false;
        }
        let Some(snap) = super::paths::snap_name() else {
            return false;
        };
        let imp = self.imp();
        if imp.snap_alert_shown.replace(true) {
            return false;
        }
        let dialog = adw::AlertDialog::new(
            Some("Duality Needs Access to GNOME Settings"),
            Some(
                "Duality runs as a snap and can't add pairs to GNOME Settings yet. \
                 Run this command in a terminal, then restart Duality:",
            ),
        );
        let commands = gtk::Label::builder()
            .label(format!("snap connect {snap}:gnome-background-properties"))
            .selectable(true)
            .xalign(0.0)
            .css_classes(["monospace"])
            .build();
        dialog.set_extra_child(Some(&commands));
        dialog.add_response("ok", "OK");
        dialog.present(Some(self));
        true
    }

    pub fn toast(&self, message: &str) {
        self.imp().toast_overlay.add_toast(adw::Toast::new(message));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_is_found_in_the_build_dir() {
        let source = gio::SettingsSchemaSource::from_directory(env!("OUT_DIR"), None, false)
            .expect("compiled schema dir");
        let schema = source.lookup(STATE_SCHEMA, false).expect("schema");
        let settings =
            gio::Settings::new_full(&schema, Some(&gio::memory_settings_backend_new()), None);
        assert_eq!(settings.int("window-width"), 960);
        assert_eq!(settings.int("window-height"), 640);
        assert!(!settings.boolean("is-maximized"));
        assert_eq!(settings.string("selected-pair"), "");
    }
}
