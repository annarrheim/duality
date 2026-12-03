//! The main application window.

use std::path::{Path, PathBuf};

use adw::prelude::*;
use adw::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gio, glib};

use duality::core::library::Pair;
use duality::core::wallpaper::{GSettingsBackend, WallpaperBackend};

use super::mini_desktop::MiniDesktop;
use super::new_pair_dialog::NewPairDialog;
use super::pair_card::PairCard;
use super::pair_object::PairObject;
use super::thumbnail::ThumbnailCache;

mod imp {
    use std::cell::{OnceCell, RefCell};

    use adw::prelude::*;
    use adw::subclass::prelude::*;
    use gtk::{gio, glib};

    use duality::core::library::Library;
    use duality::core::wallpaper::BACKGROUND_SCHEMA;

    use super::{MiniDesktop, PairCard, PairObject, ThumbnailCache};

    #[derive(gtk::CompositeTemplate)]
    #[template(resource = "/io/github/annarrheim/Duality/ui/window.ui")]
    pub struct DualityWindow {
        #[template_child]
        pub toast_overlay: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        pub stack: TemplateChild<gtk::Stack>,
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
        pub apply_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub apply_content: TemplateChild<adw::ButtonContent>,
        pub selection: OnceCell<gtk::SingleSelection>,
        pub cache: ThumbnailCache,
        pub library: OnceCell<Library>,
        pub store: gio::ListStore,
        /// Kept alive so the `changed` signal keeps firing.
        pub background: RefCell<Option<gio::Settings>>,
        /// Keeps the Apply button in sync with the selected pair's `applied` state.
        pub apply_handler: RefCell<Option<(PairObject, glib::SignalHandlerId)>>,
    }

    impl Default for DualityWindow {
        fn default() -> Self {
            Self {
                toast_overlay: TemplateChild::default(),
                stack: TemplateChild::default(),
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
                apply_button: TemplateChild::default(),
                apply_content: TemplateChild::default(),
                selection: OnceCell::new(),
                cache: ThumbnailCache::new(),
                library: OnceCell::new(),
                store: gio::ListStore::new::<super::PairObject>(),
                background: RefCell::new(None),
                apply_handler: RefCell::new(None),
            }
        }
    }

    #[gtk::template_callbacks]
    impl DualityWindow {
        #[template_callback]
        fn on_new_pair(&self) {
            let window = self.obj();
            let dialog = super::NewPairDialog::new(&window);
            let target = window.clone();
            dialog.connect_pair_added(move |_, id| {
                target.reload();
                target.select_id(id);
            });
            dialog.present(Some(&*window));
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
            self.obj().confirm_delete_selected();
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
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            let selection = gtk::SingleSelection::new(Some(self.store.clone()));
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
                }
            });
            self.grid_view.set_model(Some(&selection));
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
            let root = glib::user_data_dir().join("duality");
            match Library::open(root) {
                Ok(library) => {
                    let _ = self.library.set(library);
                    obj.reload();
                }
                Err(err) => obj.toast(&err.to_string()),
            }
        }
    }
    impl WidgetImpl for DualityWindow {}
    impl WindowImpl for DualityWindow {}
    impl ApplicationWindowImpl for DualityWindow {}
    impl AdwApplicationWindowImpl for DualityWindow {}
}

glib::wrapper! {
    pub struct DualityWindow(ObjectSubclass<imp::DualityWindow>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible, gtk::Buildable,
            gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

/// The (light, dark) wallpaper paths GNOME currently uses.
/// Any error reading them means none is applied.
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
        for pair in pairs {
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
        let selected = self.selected_pair();
        imp.split_view.set_show_sidebar(selected.is_some());
        if let Some((object, handler)) = imp.apply_handler.take() {
            object.disconnect(handler);
        }
        imp.light_preview.set_texture(None);
        imp.dark_preview.set_texture(None);
        let Some(object) = selected else {
            imp.name_label.set_text("");
            imp.subtitle_label.set_label("");
            imp.light_caption.set_label("");
            imp.dark_caption.set_label("");
            return;
        };
        let pair = object.pair();
        imp.name_label.set_text(&object.name());
        imp.subtitle_label.set_label(&subtitle(&pair));
        imp.light_caption.set_label(&format!(
            "Light \u{b7} {}",
            pair.manifest.light.original_name
        ));
        imp.dark_caption
            .set_label(&format!("Dark \u{b7} {}", pair.manifest.dark.original_name));
        imp.settings_row.set_active(pair.manifest.show_in_settings);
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

    fn update_apply_button(&self, applied: bool) {
        let imp = self.imp();
        imp.apply_button.set_sensitive(!applied);
        imp.apply_content
            .set_label(if applied { "Applied" } else { "Apply" });
        imp.apply_content.set_icon_name(if applied {
            "object-select-symbolic"
        } else {
            ""
        });
    }

    /// Shows the pair's previews, loading them first when they are not cached.
    fn show_textures(&self, pair: &Pair) {
        let imp = self.imp();
        if let Some((light, dark)) = imp.cache.get(pair.id()) {
            imp.light_preview.set_texture(Some(&light));
            imp.dark_preview.set_texture(Some(&dark));
            return;
        }
        let window = self.clone();
        let pair = pair.clone();
        glib::spawn_future_local(async move {
            let result = window.imp().cache.load(&pair).await;
            let still_selected = window
                .selected_pair()
                .is_some_and(|selected| selected.id() == pair.id());
            if let (true, Ok((light, dark))) = (still_selected, result) {
                window.imp().light_preview.set_texture(Some(&light));
                window.imp().dark_preview.set_texture(Some(&dark));
            }
        });
    }

    fn select_id(&self, id: &str) {
        let imp = self.imp();
        let Some(selection) = imp.selection.get() else {
            return;
        };
        let position = (0..imp.store.n_items()).find(|&i| {
            imp.store
                .item(i)
                .and_downcast::<PairObject>()
                .is_some_and(|pair| pair.id() == id)
        });
        if let Some(position) = position {
            selection.set_selected(position);
        }
    }

    fn apply_selected(&self) {
        let (Some(pair), Some(library)) = (self.selected_pair(), self.imp().library.get()) else {
            return;
        };
        let result = GSettingsBackend::new()
            .map_err(|err| err.to_string())
            .and_then(|backend| {
                library
                    .apply(&pair.id(), &backend)
                    .map_err(|err| err.to_string())
            });
        match result {
            Ok(()) => {
                let store = &self.imp().store;
                for i in 0..store.n_items() {
                    if let Some(other) = store.item(i).and_downcast::<PairObject>() {
                        other.set_applied(other == pair);
                    }
                }
                self.toast(&format!("Wallpaper set to \"{}\"", pair.name()));
            }
            Err(err) => self.toast(&err),
        }
    }

    fn confirm_delete_selected(&self) {
        let Some(pair) = self.selected_pair() else {
            return;
        };
        let name = pair.name();
        let (body, delete_label) = if pair.applied() {
            (
                "This pair is your current wallpaper. Deleting it will leave GNOME pointing at missing files.",
                "Delete Anyway",
            )
        } else {
            (
                "Its images will be removed from Duality\u{2019}s library.",
                "Delete",
            )
        };
        let dialog = adw::AlertDialog::new(Some(&format!("Delete \"{name}\"?")), Some(body));
        dialog.add_response("cancel", "Cancel");
        dialog.add_response("delete", delete_label);
        dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let window = self.clone();
        dialog.connect_response(None, move |_, response| {
            if response == "delete" {
                window.delete_pair(&pair);
            }
        });
        dialog.present(Some(self));
    }

    fn delete_pair(&self, pair: &PairObject) {
        let imp = self.imp();
        let Some(library) = imp.library.get() else {
            return;
        };
        let id = pair.id();
        if let Err(err) = library.remove(&id) {
            self.toast(&err.to_string());
            return;
        }
        if let Some(selection) = imp.selection.get() {
            selection.set_selected(gtk::INVALID_LIST_POSITION);
        }
        if let Some(position) = imp.store.find(pair) {
            imp.store.remove(position);
        }
        imp.cache.remove(&id);
        self.update_page();
        self.toast(&format!("\"{}\" deleted", pair.name()));
    }

    pub fn toast(&self, message: &str) {
        self.imp().toast_overlay.add_toast(adw::Toast::new(message));
    }
}
