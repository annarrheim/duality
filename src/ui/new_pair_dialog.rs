//! The New Pair dialog: pick a light and a dark image, then add and apply the pair.

use adw::prelude::*;
use adw::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gdk, gdk_pixbuf, gio, glib};
use std::path::PathBuf;

use duality::core::images;
use duality::core::library::Library;
use duality::core::wallpaper::GSettingsBackend;

use super::window::DualityWindow;

#[derive(Debug, Clone, Copy)]
enum Slot {
    Light,
    Dark,
}

mod imp {
    use std::cell::{Cell, OnceCell, RefCell};
    use std::path::PathBuf;
    use std::sync::OnceLock;

    use adw::prelude::AdwDialogExt;
    use adw::subclass::prelude::*;
    use glib::prelude::StaticType;
    use glib::subclass::Signal;
    use gtk::glib;

    use super::DualityWindow;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/annarrheim/Duality/ui/new-pair-dialog.ui")]
    pub struct NewPairDialog {
        #[template_child]
        pub toast_overlay: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        pub light_drop_area: TemplateChild<gtk::Overlay>,
        #[template_child]
        pub dark_drop_area: TemplateChild<gtk::Overlay>,
        #[template_child]
        pub light_picture: TemplateChild<gtk::Picture>,
        #[template_child]
        pub dark_picture: TemplateChild<gtk::Picture>,
        #[template_child]
        pub light_placeholder: TemplateChild<gtk::Box>,
        #[template_child]
        pub dark_placeholder: TemplateChild<gtk::Box>,
        #[template_child]
        pub light_chip: TemplateChild<gtk::Label>,
        #[template_child]
        pub dark_chip: TemplateChild<gtk::Label>,
        #[template_child]
        pub light_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub dark_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub add_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub name_row: TemplateChild<adw::EntryRow>,
        #[template_child]
        pub show_row: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub apply_row: TemplateChild<adw::SwitchRow>,
        pub name_edited: Cell<bool>,
        pub prefilling: Cell<bool>,
        pub adding: Cell<bool>,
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
        fn on_cancel(&self) {
            self.obj().close();
        }

        #[template_callback]
        fn on_add(&self) {
            self.obj().add_pair();
        }

        #[template_callback]
        fn on_name_changed(&self) {
            if !self.prefilling.get() {
                self.name_edited.set(true);
            }
            self.obj().update_add_sensitivity();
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
        dialog.setup_drop(Slot::Light);
        dialog.setup_drop(Slot::Dark);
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

    /// Shows `message` inside the dialog, for errors raised while it is open.
    fn toast(&self, message: &str) {
        self.imp().toast_overlay.add_toast(adw::Toast::new(message));
    }

    fn toast_parent(&self, message: &str) {
        if let Some(window) = self.parent_window() {
            window.toast(message);
        }
    }

    fn setup_drop(&self, slot: Slot) {
        let imp = self.imp();
        let area = match slot {
            Slot::Light => &*imp.light_drop_area,
            Slot::Dark => &*imp.dark_drop_area,
        };
        let this = self.downgrade();
        super::dnd::attach(area, move |dropped| {
            let Some(this) = this.upgrade() else {
                return;
            };
            match dropped {
                Ok(path) => this.load_preview(slot, path),
                Err(err) => this.toast(&err.to_string()),
            }
        });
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
                            this.toast(&format!("Couldn't open file chooser: {err}"));
                        }
                        return;
                    }
                };
                let Some(path) = file.path() else {
                    this.toast("Only local files are supported");
                    return;
                };
                this.load_preview(slot, path);
            },
        );
    }

    /// Loads the first path into the Light slot and the second into the Dark slot.
    pub fn prefill(&self, paths: Vec<PathBuf>) {
        let mut paths = paths.into_iter();
        let this = self.clone();
        glib::spawn_future_local(async move {
            // Load Light first so the name pre-fill always comes from the Light image.
            if let Some(path) = paths.next() {
                this.clone().load_preview_async(Slot::Light, path).await;
            }
            if let Some(path) = paths.next() {
                this.clone().load_preview_async(Slot::Dark, path).await;
            }
        });
    }

    /// Decodes the image off the main thread, then updates the slot.
    fn load_preview(&self, slot: Slot, path: PathBuf) {
        glib::spawn_future_local(self.clone().load_preview_async(slot, path));
    }

    async fn load_preview_async(self, slot: Slot, path: PathBuf) {
        let this = self.clone();
        match slot {
            Slot::Light => *self.imp().light_pending.borrow_mut() = Some(path.clone()),
            Slot::Dark => *self.imp().dark_pending.borrow_mut() = Some(path.clone()),
        }
        let decode_path = path.clone();
        let decoded = gio::spawn_blocking(move || {
            images::check(&decode_path).map_err(|err| Some(err.to_string()))?;
            let texture =
                gdk::Texture::from_file(&gio::File::for_path(&decode_path)).map_err(|_| None)?;
            let size = gdk_pixbuf::Pixbuf::file_info(&decode_path)
                .map_or((texture.width(), texture.height()), |(_, w, h)| (w, h));
            Ok::<_, Option<String>>((texture, size))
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
        if let Ok(Ok((texture, size))) = decoded {
            this.set_slot(slot, path, &texture, size);
        } else if let Ok(Err(Some(message))) = decoded {
            this.toast(&message);
        } else {
            let name = path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            this.toast(&format!("Couldn't open {name}"));
        }
    }

    fn set_slot(&self, slot: Slot, path: PathBuf, texture: &gdk::Texture, size: (i32, i32)) {
        let imp = self.imp();
        let file_name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let chip = format!("{file_name} · {}×{}", size.0, size.1);
        let (picture, placeholder, chip_label, button, path_cell) = match slot {
            Slot::Light => (
                &*imp.light_picture,
                &*imp.light_placeholder,
                &*imp.light_chip,
                &*imp.light_button,
                &imp.light_path,
            ),
            Slot::Dark => (
                &*imp.dark_picture,
                &*imp.dark_placeholder,
                &*imp.dark_chip,
                &*imp.dark_button,
                &imp.dark_path,
            ),
        };
        picture.set_paintable(Some(texture));
        placeholder.set_visible(false);
        chip_label.set_label(&chip);
        chip_label.set_visible(true);
        button.set_label("Change…");
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned());
        *path_cell.borrow_mut() = Some(path);
        if !imp.name_edited.get()
            && imp.name_row.text().is_empty()
            && let Some(stem) = stem
        {
            imp.prefilling.set(true);
            imp.name_row.set_text(&stem);
            imp.prefilling.set(false);
        }
        self.update_add_sensitivity();
    }

    fn add_pair(&self) {
        let imp = self.imp();
        let (Some(light), Some(dark)) = (
            imp.light_path.borrow().clone(),
            imp.dark_path.borrow().clone(),
        ) else {
            return;
        };
        let name = imp.name_row.text().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let show = imp.show_row.is_active();
        let apply = imp.apply_row.is_active();
        imp.adding.set(true);
        imp.add_button.set_sensitive(false);
        let this = self.clone();
        glib::spawn_future_local(async move {
            let root = glib::user_data_dir().join("duality");
            let worker_root = root.clone();
            let toast_name = name.clone();
            let added = gio::spawn_blocking(move || {
                let library = Library::open(worker_root)?.with_gnome_properties(
                    glib::user_data_dir().join("gnome-background-properties"),
                );
                let pair = library.add(&name, &light, &dark)?;
                let id = pair.id().to_owned();
                let hide_error = if show {
                    None
                } else {
                    library
                        .set_show_in_settings(&id, false)
                        .err()
                        .map(|e| e.to_string())
                };
                Ok::<_, duality::core::library::LibraryError>((id, hide_error))
            })
            .await;
            let (id, hide_error) = match added {
                Ok(Ok(added)) => added,
                Ok(Err(err)) => {
                    this.toast(&err.to_string());
                    this.imp().adding.set(false);
                    this.update_add_sensitivity();
                    return;
                }
                Err(_) => {
                    this.toast("Adding the pair failed unexpectedly");
                    this.imp().adding.set(false);
                    this.update_add_sensitivity();
                    return;
                }
            };
            // The pair is in the library now: always report it and close.
            this.emit_by_name::<()>("pair-added", &[&id]);
            this.close();
            if let Some(err) = &hide_error {
                this.toast_parent(&format!(
                    "Added, but couldn't hide it from GNOME Settings: {err}"
                ));
            }
            if apply {
                let applied = Library::open(root).and_then(|library| {
                    let library = library.with_gnome_properties(
                        glib::user_data_dir().join("gnome-background-properties"),
                    );
                    let backend = GSettingsBackend::new()?;
                    library.apply(&id, &backend)
                });
                match applied {
                    Ok(()) if hide_error.is_none() => this.toast_parent("Wallpaper applied"),
                    Ok(()) => {}
                    Err(err) => this.toast_parent(&err.to_string()),
                }
            } else if hide_error.is_none() {
                this.toast_parent(&format!("\"{toast_name}\" added"));
            }
        });
    }

    fn update_add_sensitivity(&self) {
        let imp = self.imp();
        imp.add_button.set_sensitive(
            !imp.adding.get()
                && imp.light_path.borrow().is_some()
                && imp.dark_path.borrow().is_some()
                && !imp.name_row.text().trim().is_empty(),
        );
    }
}
