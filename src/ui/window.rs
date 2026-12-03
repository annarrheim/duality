//! The main application window.

use adw::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gio, glib};

use duality::core::wallpaper::{GSettingsBackend, WallpaperBackend};

use super::new_pair_dialog::NewPairDialog;
use super::pair_object::PairObject;

mod imp {
    use std::cell::OnceCell;

    use adw::prelude::AdwDialogExt;
    use adw::subclass::prelude::*;
    use gtk::{gio, glib};

    use duality::core::library::Library;

    #[derive(Debug, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/annarrheim/Duality/ui/window.ui")]
    pub struct DualityWindow {
        #[template_child]
        pub toast_overlay: TemplateChild<adw::ToastOverlay>,
        pub library: OnceCell<Library>,
        pub store: gio::ListStore,
    }

    impl Default for DualityWindow {
        fn default() -> Self {
            Self {
                toast_overlay: TemplateChild::default(),
                library: OnceCell::new(),
                store: gio::ListStore::new::<super::PairObject>(),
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
            dialog.connect_pair_added(move |_, _id| target.reload());
            dialog.present(Some(&*window));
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
}
