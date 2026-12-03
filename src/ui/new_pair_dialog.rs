//! The New Pair dialog: pick a light and a dark image, then add and apply the pair.

use adw::prelude::*;
use adw::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gdk, gio, glib};
use std::path::PathBuf;

use duality::core::library::Library;
use duality::core::wallpaper::GSettingsBackend;

use super::window::DualityWindow;

#[derive(Debug, Clone, Copy)]
enum Slot {
    Light,
    Dark,
}

mod imp {
    use std::cell::{OnceCell, RefCell};
    use std::path::PathBuf;
    use std::sync::OnceLock;

    use adw::subclass::prelude::*;
    use glib::prelude::StaticType;
    use glib::subclass::Signal;
    use gtk::glib;

    use super::DualityWindow;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/annarrheim/Duality/ui/new-pair-dialog.ui")]
    pub struct NewPairDialog {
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
        pub window: OnceCell<glib::WeakRef<DualityWindow>>,
    }

    #[gtk::template_callbacks]
    impl NewPairDialog {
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
    impl ObjectSubclass for NewPairDialog {
        const NAME: &'static str = "DualityNewPairDialog";
        type Type = super::NewPairDialog;
        type ParentType = adw::Dialog;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for NewPairDialog {
        fn signals() -> &'static [Signal] {
            static SIGNALS: OnceLock<Vec<Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| {
                vec![
                    Signal::builder("pair-added")
                        .param_types([String::static_type()])
                        .build(),
                ]
            })
        }
    }
    impl WidgetImpl for NewPairDialog {}
    impl AdwDialogImpl for NewPairDialog {}
}

glib::wrapper! {
    pub struct NewPairDialog(ObjectSubclass<imp::NewPairDialog>)
        @extends adw::Dialog, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl NewPairDialog {
    pub fn new(window: &DualityWindow) -> Self {
        let dialog: Self = glib::Object::new();
        let _ = dialog.imp().window.set(window.downgrade());
        dialog
    }

    /// Calls `f` with the new pair's id after a successful add and apply.
    pub fn connect_pair_added<F: Fn(&Self, &str) + 'static>(&self, f: F) -> glib::SignalHandlerId {
        self.connect_closure(
            "pair-added",
            false,
            glib::closure_local!(move |dialog: &Self, id: &str| f(dialog, id)),
        )
    }

    fn parent_window(&self) -> Option<DualityWindow> {
        self.imp().window.get().and_then(glib::WeakRef::upgrade)
    }

    fn toast_parent(&self, message: &str) {
        if let Some(window) = self.parent_window() {
            window.toast(message);
        }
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

        let this = self.clone();
        dialog.open(
            self.parent_window().as_ref(),
            gio::Cancellable::NONE,
            move |result| {
                let file = match result {
                    Ok(file) => file,
                    Err(err) => {
                        let cancelled = err.matches(gtk::DialogError::Dismissed)
                            || err.matches(gtk::DialogError::Cancelled);
                        if !cancelled {
                            this.toast_parent(&format!("Couldn't open file chooser: {err}"));
                        }
                        return;
                    }
                };
                let Some(path) = file.path() else {
                    this.toast_parent("Only local files are supported");
                    return;
                };
                this.load_preview(slot, path);
            },
        );
    }

    /// Decodes the image off the main thread, then updates the slot.
    fn load_preview(&self, slot: Slot, path: PathBuf) {
        let this = self.clone();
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
            let imp = this.imp();
            let pending = match slot {
                Slot::Light => &imp.light_pending,
                Slot::Dark => &imp.dark_pending,
            };
            if pending.borrow().as_ref() != Some(&path) {
                return;
            }
            pending.take();
            if let Ok(Ok(texture)) = texture {
                this.set_slot(slot, path, &texture);
            } else {
                let name = path
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                this.toast_parent(&format!("Couldn't open {name}"));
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
        self.update_apply_sensitivity();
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
        let this = self.clone();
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
            let id = match added {
                Ok(Ok(id)) => id,
                Ok(Err(err)) => {
                    this.toast_parent(&err.to_string());
                    this.update_apply_sensitivity();
                    return;
                }
                Err(_) => {
                    this.toast_parent("Adding the pair failed unexpectedly");
                    this.update_apply_sensitivity();
                    return;
                }
            };
            // The pair is in the library now: always report it and close.
            this.emit_by_name::<()>("pair-added", &[&id]);
            this.close();
            let applied = Library::open(root).and_then(|library| {
                let backend = GSettingsBackend::new()?;
                library.apply(&id, &backend)
            });
            match applied {
                Ok(()) => this.toast_parent("Wallpaper applied"),
                Err(err) => this.toast_parent(&err.to_string()),
            }
        });
    }

    fn update_apply_sensitivity(&self) {
        let imp = self.imp();
        imp.apply_button
            .set_sensitive(imp.light_path.borrow().is_some() && imp.dark_path.borrow().is_some());
    }
}
