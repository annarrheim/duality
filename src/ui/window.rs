//! The main application window.

use adw::subclass::prelude::ObjectSubclassIsExt;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::path::PathBuf;

use duality::core::library::Library;
use duality::core::wallpaper::{GSettingsBackend, WallpaperBackend};

use super::pair_object::PairObject;

#[derive(Debug, Clone, Copy)]
enum Slot {
    Light,
    Dark,
}

mod imp {
    use std::cell::{OnceCell, RefCell};
    use std::path::PathBuf;

    use adw::subclass::prelude::*;
    use gtk::{gio, glib};

    use duality::core::library::Library;

    #[derive(Debug, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/annarrheim/Duality/ui/window.ui")]
    pub struct DualityWindow {
        #[template_child]
        pub toast_overlay: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        pub light_picture: TemplateChild<gtk::Picture>,
        #[template_child]
        pub dark_picture: TemplateChild<gtk::Picture>,
        #[template_child]
        pub apply_button: TemplateChild<gtk::Button>,
        pub light_path: RefCell<Option<PathBuf>>,
        pub dark_path: RefCell<Option<PathBuf>>,
        pub light_pending: RefCell<Option<PathBuf>>,
        pub dark_pending: RefCell<Option<PathBuf>>,
        pub library: OnceCell<Library>,
        pub store: gio::ListStore,
    }

    impl Default for DualityWindow {
        fn default() -> Self {
            Self {
                toast_overlay: TemplateChild::default(),
                light_picture: TemplateChild::default(),
                dark_picture: TemplateChild::default(),
                apply_button: TemplateChild::default(),
                light_path: RefCell::default(),
                dark_path: RefCell::default(),
                light_pending: RefCell::default(),
                dark_pending: RefCell::default(),
                library: OnceCell::new(),
                store: gio::ListStore::new::<super::PairObject>(),
            }
        }
    }

    #[gtk::template_callbacks]
    impl DualityWindow {
        #[template_callback]
        fn on_choose_light(&self) {
            self.obj().choose(super::Slot::Light);
        }

        #[template_callback]
        fn on_choose_dark(&self) {
            self.obj().choose(super::Slot::Dark);
        }

        #[template_callback]
        fn on_apply(&self) {
            self.obj().apply();
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for DualityWindow {
        const NAME: &'static str = "DualityWindow";
        type Type = super::DualityWindow;
        type ParentType = adw::ApplicationWindow;

        fn class_init(klass: &mut Self::Class) {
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

impl DualityWindow {
    pub fn new(app: &adw::Application) -> Self {
        glib::Object::builder().property("application", app).build()
    }

    /// Rebuilds the store from the library, newest first.
    #[allow(dead_code)] // used from S04 T4
    pub fn reload(&self) {
        let imp = self.imp();
        imp.store.remove_all();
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
        // Any error reading the current wallpaper means none is applied.
        let (light, dark) = GSettingsBackend::new()
            .and_then(|backend| backend.current())
            .unwrap_or((None, None));
        for pair in pairs {
            let applied = light.is_some()
                && dark.is_some()
                && light.as_deref() == Some(pair.light_path().as_path())
                && dark.as_deref() == Some(pair.dark_path().as_path());
            imp.store.append(&PairObject::new(pair, applied));
        }
    }

    pub fn toast(&self, message: &str) {
        self.imp().toast_overlay.add_toast(adw::Toast::new(message));
    }

    /// Opens a file dialog filtered to images and loads the choice into `slot`.
    fn choose(&self, slot: Slot) {
        let filter = gtk::FileFilter::new();
        filter.add_mime_type("image/*");
        filter.set_name(Some("Images"));
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        filters.append(&filter);

        let dialog = gtk::FileDialog::builder()
            .title(match slot {
                Slot::Light => "Choose Light Wallpaper",
                Slot::Dark => "Choose Dark Wallpaper",
            })
            .filters(&filters)
            .default_filter(&filter)
            .modal(true)
            .build();

        let window = self.clone();
        dialog.open(Some(self), gio::Cancellable::NONE, move |result| {
            let file = match result {
                Ok(file) => file,
                Err(err) => {
                    let cancelled = err.matches(gtk::DialogError::Dismissed)
                        || err.matches(gtk::DialogError::Cancelled);
                    if !cancelled {
                        window.toast(&format!("Couldn't open file chooser: {err}"));
                    }
                    return;
                }
            };
            let Some(path) = file.path() else {
                window.toast("Only local files are supported");
                return;
            };
            window.load_preview(slot, path);
        });
    }

    /// Decodes the image off the main thread, then updates the slot.
    fn load_preview(&self, slot: Slot, path: PathBuf) {
        let window = self.clone();
        match slot {
            Slot::Light => *self.imp().light_pending.borrow_mut() = Some(path.clone()),
            Slot::Dark => *self.imp().dark_pending.borrow_mut() = Some(path.clone()),
        }
        glib::spawn_future_local(async move {
            let decode_path = path.clone();
            let texture = gio::spawn_blocking(move || {
                gdk::Texture::from_file(&gio::File::for_path(&decode_path))
            })
            .await;
            // Drop stale results: the slot's pending path must still be the one we decoded.
            let imp = window.imp();
            let pending = match slot {
                Slot::Light => &imp.light_pending,
                Slot::Dark => &imp.dark_pending,
            };
            if pending.borrow().as_ref() != Some(&path) {
                return;
            }
            pending.take();
            if let Ok(Ok(texture)) = texture {
                window.set_slot(slot, path, &texture);
            } else {
                let name = path
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                window.toast(&format!("Couldn't open {name}"));
            }
        });
    }

    fn set_slot(&self, slot: Slot, path: PathBuf, texture: &gdk::Texture) {
        let imp = self.imp();
        match slot {
            Slot::Light => {
                imp.light_picture.set_paintable(Some(texture));
                *imp.light_path.borrow_mut() = Some(path);
            }
            Slot::Dark => {
                imp.dark_picture.set_paintable(Some(texture));
                *imp.dark_path.borrow_mut() = Some(path);
            }
        }
        imp.apply_button
            .set_sensitive(imp.light_path.borrow().is_some() && imp.dark_path.borrow().is_some());
    }

    fn apply(&self) {
        let imp = self.imp();
        let (Some(light), Some(dark)) = (
            imp.light_path.borrow().clone(),
            imp.dark_path.borrow().clone(),
        ) else {
            return;
        };
        imp.apply_button.set_sensitive(false);
        let window = self.clone();
        glib::spawn_future_local(async move {
            let root = glib::user_data_dir().join("duality");
            let name = light
                .file_stem()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            let worker_root = root.clone();
            let added = gio::spawn_blocking(move || {
                Library::open(worker_root)
                    .and_then(|library| library.add(&name, &light, &dark))
                    .map(|pair| pair.id().to_owned())
            })
            .await;
            let result = match added {
                Ok(Ok(id)) => Library::open(root).and_then(|library| {
                    let backend = GSettingsBackend::new()?;
                    library.apply(&id, &backend)
                }),
                Ok(Err(err)) => Err(err),
                Err(_) => {
                    window.toast("Applying the wallpaper failed unexpectedly");
                    window.update_apply_sensitivity();
                    return;
                }
            };
            match result {
                Ok(()) => window.toast("Wallpaper applied"),
                Err(err) => window.toast(&err.to_string()),
            }
            window.update_apply_sensitivity();
        });
    }

    fn update_apply_sensitivity(&self) {
        let imp = self.imp();
        imp.apply_button
            .set_sensitive(imp.light_path.borrow().is_some() && imp.dark_path.borrow().is_some());
    }
}
