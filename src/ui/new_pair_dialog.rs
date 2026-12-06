//! The New Pair dialog: pick a light and a dark image, then add and apply the pair.

use adw::prelude::*;
use adw::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gdk, gio, glib};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

use duality::core::crop::{self, Rect};
use duality::core::images;
use duality::core::library::{Library, NewImage, Pair};
use duality::core::wallpaper::GSettingsBackend;

use super::crop_dialog::CropDialog;
use super::crop_support::{Pixels, screen_ratio};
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

    use super::{DualityWindow, SlotCrop};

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
        pub light_crop_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub dark_crop_button: TemplateChild<gtk::Button>,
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
        pub closed: Cell<bool>,
        /// Running crop jobs per slot; the Crop button shows a spinner while above 0.
        pub light_crop_busy: Cell<u32>,
        pub dark_crop_busy: Cell<u32>,
        pub light_gen: Cell<u64>,
        pub dark_gen: Cell<u64>,
        pub light_path: RefCell<Option<PathBuf>>,
        pub dark_path: RefCell<Option<PathBuf>>,
        pub light_pending: RefCell<Option<PathBuf>>,
        pub dark_pending: RefCell<Option<PathBuf>>,
        pub light_crop: RefCell<Option<SlotCrop>>,
        pub dark_crop: RefCell<Option<SlotCrop>>,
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
        fn on_crop_light(&self) {
            self.obj().crop(super::Slot::Light);
        }

        #[template_callback]
        fn on_crop_dark(&self) {
            self.obj().crop(super::Slot::Dark);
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
        dialog.connect_closed(|d| d.imp().closed.set(true));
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
            // Oriented like the crop dialog, so a rotated photo looks the same in both.
            let pixels = Pixels::load(&decode_path).map_err(|_| None)?;
            Ok::<_, Option<String>>((pixels.texture(), pixels.size()))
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

    /// Bumps and returns the slot's generation. Jobs started before a change
    /// to the slot's image or crop compare against it to drop stale results.
    fn bump_gen(&self, slot: Slot) -> u64 {
        let imp = self.imp();
        let cell = match slot {
            Slot::Light => &imp.light_gen,
            Slot::Dark => &imp.dark_gen,
        };
        let next = cell.get().wrapping_add(1);
        cell.set(next);
        next
    }

    fn current_gen(&self, slot: Slot) -> u64 {
        match slot {
            Slot::Light => self.imp().light_gen.get(),
            Slot::Dark => self.imp().dark_gen.get(),
        }
    }

    fn slot_parts(&self, slot: Slot) -> SlotParts<'_> {
        let imp = self.imp();
        match slot {
            Slot::Light => SlotParts {
                picture: &imp.light_picture,
                placeholder: &imp.light_placeholder,
                chip: &imp.light_chip,
                button: &imp.light_button,
                crop_button: &imp.light_crop_button,
                path: &imp.light_path,
                crop: &imp.light_crop,
            },
            Slot::Dark => SlotParts {
                picture: &imp.dark_picture,
                placeholder: &imp.dark_placeholder,
                chip: &imp.dark_chip,
                button: &imp.dark_button,
                crop_button: &imp.dark_crop_button,
                path: &imp.dark_path,
                crop: &imp.dark_crop,
            },
        }
    }

    /// Shows `texture` in the slot's card with `chip` as its caption.
    fn show_preview(&self, slot: Slot, texture: &gdk::Texture, chip: &str) {
        let parts = self.slot_parts(slot);
        parts.picture.set_paintable(Some(texture));
        parts.placeholder.set_visible(false);
        parts.chip.set_label(chip);
        parts.chip.set_visible(true);
    }

    /// Sets a new image for `slot`. Any crop of the previous image is dropped.
    fn set_slot(&self, slot: Slot, path: PathBuf, texture: &gdk::Texture, size: (i32, i32)) {
        let imp = self.imp();
        let chip = format!("{} · {}×{}", file_name(&path), size.0, size.1);
        self.show_preview(slot, texture, &chip);
        let parts = self.slot_parts(slot);
        parts.button.set_label("Change…");
        parts.crop.take();
        self.bump_gen(slot);
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned());
        *parts.path.borrow_mut() = Some(path);
        if !imp.name_edited.get()
            && imp.name_row.text().is_empty()
            && let Some(stem) = stem
        {
            imp.prefilling.set(true);
            imp.name_row.set_text(&stem);
            imp.prefilling.set(false);
        }
        self.update_crop_sensitivity(slot);
        self.update_add_sensitivity();
    }

    /// Decodes the slot's image off the main thread, then opens the crop dialog.
    fn crop(&self, slot: Slot) {
        if self.imp().adding.get() {
            return;
        }
        let parts = self.slot_parts(slot);
        let Some(path) = parts.path.borrow().clone() else {
            return;
        };
        // Busy (insensitive) while decoding, so a double click opens one dialog.
        self.set_crop_busy(slot, true);
        let this = self.clone();
        glib::spawn_future_local(async move {
            let decode_path = path.clone();
            let decoded = gio::spawn_blocking(move || {
                let pixels = Pixels::load(&decode_path).ok()?;
                let texture = pixels.texture();
                Some((pixels, texture))
            })
            .await;
            this.set_crop_busy(slot, false);
            if this.imp().closed.get() {
                return; // The dialog was closed while decoding.
            }
            if this.slot_parts(slot).path.borrow().as_ref() != Some(&path) {
                return; // The slot got another image meanwhile.
            }
            let Ok(Some((pixels, texture))) = decoded else {
                this.toast(&format!("Couldn't open {}", file_name(&path)));
                return;
            };
            this.open_crop_dialog(slot, path, pixels, texture);
        });
    }

    fn open_crop_dialog(&self, slot: Slot, path: PathBuf, pixels: Pixels, texture: gdk::Texture) {
        // Keep the previous box only if it still fits the image.
        let initial = (*self.slot_parts(slot).crop.borrow())
            .map(|c| c.rect)
            .filter(|r| {
                r.x >= 0
                    && r.y >= 0
                    && r.x.saturating_add(r.w) <= pixels.width
                    && r.y.saturating_add(r.h) <= pixels.height
            });
        let dialog = CropDialog::new(&texture, screen_ratio(self), initial);
        let this = self.downgrade();
        dialog.connect_cropped(move |_, rect, destructive| {
            if let Some(this) = this.upgrade() {
                this.apply_crop(slot, &path, &pixels, &texture, rect, !destructive);
            }
        });
        dialog.present(Some(self));
    }

    /// Stores `rect` as the slot's crop and previews it. A rect covering the
    /// whole image clears the crop instead.
    fn apply_crop(
        &self,
        slot: Slot,
        path: &Path,
        pixels: &Pixels,
        full: &gdk::Texture,
        rect: Rect,
        keep_original: bool,
    ) {
        let parts = self.slot_parts(slot);
        if parts.path.borrow().as_deref() != Some(path) {
            return;
        }
        let name = file_name(path);
        let whole = Rect {
            x: 0,
            y: 0,
            w: pixels.width,
            h: pixels.height,
        };
        if rect == whole {
            self.bump_gen(slot);
            parts.crop.take();
            let chip = format!("{name} · {}×{}", whole.w, whole.h);
            self.show_preview(slot, full, &chip);
            return;
        }
        let generation = self.bump_gen(slot);
        let pixels = pixels.clone();
        let path = path.to_path_buf();
        let this = self.clone();
        self.set_crop_busy(slot, true);
        glib::spawn_future_local(async move {
            let cropped = gio::spawn_blocking(move || {
                crop::crop_pixbuf(&pixels.pixbuf(), rect)
                    .map(|p| Pixels::from_pixbuf(&p).texture())
                    .map_err(|e| e.to_string())
            })
            .await;
            this.set_crop_busy(slot, false);
            let parts = this.slot_parts(slot);
            if parts.path.borrow().as_ref() != Some(&path) || this.current_gen(slot) != generation {
                return;
            }
            match cropped {
                Ok(Ok(texture)) => {
                    *parts.crop.borrow_mut() = Some(SlotCrop {
                        rect,
                        keep_original,
                    });
                    let chip = format!("{name} · {}×{} (cropped)", rect.w, rect.h);
                    this.show_preview(slot, &texture, &chip);
                }
                Ok(Err(message)) => this.toast(&message),
                Err(_) => this.toast(&format!("Couldn't crop {name}")),
            }
        });
    }

    fn crop_busy_cell(&self, slot: Slot) -> &std::cell::Cell<u32> {
        match slot {
            Slot::Light => &self.imp().light_crop_busy,
            Slot::Dark => &self.imp().dark_crop_busy,
        }
    }

    /// Marks one crop job of `slot` as started or ended. While any runs, the
    /// Crop button shows a spinner instead of its label.
    fn set_crop_busy(&self, slot: Slot, busy: bool) {
        let cell = self.crop_busy_cell(slot);
        let was_busy = cell.get() > 0;
        cell.set(if busy {
            cell.get() + 1
        } else {
            cell.get().saturating_sub(1)
        });
        let now_busy = cell.get() > 0;
        if now_busy != was_busy {
            let button = self.slot_parts(slot).crop_button;
            if now_busy {
                // Keep the button's width while the label is gone.
                let width = button.width();
                if width > 0 {
                    button.set_width_request(width);
                }
                let spinner = adw::Spinner::new();
                spinner.set_size_request(16, 16);
                button.set_child(Some(&spinner));
            } else {
                button.set_label("Crop…");
            }
        }
        self.update_crop_sensitivity(slot);
    }

    fn update_crop_sensitivity(&self, slot: Slot) {
        let parts = self.slot_parts(slot);
        parts.crop_button.set_sensitive(
            !self.imp().adding.get()
                && self.crop_busy_cell(slot).get() == 0
                && parts.path.borrow().is_some(),
        );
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
        let light_crop = *imp.light_crop.borrow();
        let dark_crop = *imp.dark_crop.borrow();
        imp.adding.set(true);
        imp.add_button.set_sensitive(false);
        self.update_crop_sensitivity(Slot::Light);
        self.update_crop_sensitivity(Slot::Dark);
        let this = self.clone();
        glib::spawn_future_local(async move {
            let root = super::paths::library_root();
            let worker_root = root.clone();
            let toast_name = name.clone();
            let added = gio::spawn_blocking(move || {
                let library = Library::open(worker_root)
                    .map_err(|e| e.to_string())?
                    .with_gnome_properties(super::paths::gnome_properties_dir());
                let pair = add_cropped(&library, &name, (&light, light_crop), (&dark, dark_crop))?;
                let id = pair.id().to_owned();
                let hide_error = if show {
                    None
                } else {
                    library
                        .set_show_in_settings(&id, false)
                        .err()
                        .map(|e| e.to_string())
                };
                Ok::<_, String>((id, hide_error))
            })
            .await;
            let (id, hide_error) = match added {
                Ok(Ok(added)) => added,
                Ok(Err(err)) => {
                    this.add_failed(&err);
                    return;
                }
                Err(_) => {
                    this.add_failed("Adding the pair failed unexpectedly");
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
                    let library =
                        library.with_gnome_properties(super::paths::gnome_properties_dir());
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

    /// Reports a failed add and lets the user try again.
    fn add_failed(&self, message: &str) {
        self.toast(message);
        self.imp().adding.set(false);
        self.update_add_sensitivity();
        self.update_crop_sensitivity(Slot::Light);
        self.update_crop_sensitivity(Slot::Dark);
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

/// A pending crop of one slot and whether to keep the full original.
#[derive(Debug, Clone, Copy)]
pub struct SlotCrop {
    pub rect: Rect,
    pub keep_original: bool,
}

/// The widgets and state of one image slot.
struct SlotParts<'a> {
    picture: &'a gtk::Picture,
    placeholder: &'a gtk::Box,
    chip: &'a gtk::Label,
    button: &'a gtk::Button,
    crop_button: &'a gtk::Button,
    path: &'a RefCell<Option<PathBuf>>,
    crop: &'a RefCell<Option<SlotCrop>>,
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

fn new_image<'a>(
    (src, crop): (&'a Path, Option<SlotCrop>),
    baked: Option<&'a Path>,
) -> NewImage<'a> {
    NewImage {
        path: baked.unwrap_or(src),
        original: crop
            .filter(|c| c.keep_original)
            .map(|c| (src, c.rect.into())),
    }
}

/// Adds the pair, first baking any crop into a copy in a temporary folder.
///
/// With no crop this is exactly `Library::add`. The temporary folder is
/// removed whatever the outcome.
fn add_cropped(
    library: &Library,
    name: &str,
    light: (&Path, Option<SlotCrop>),
    dark: (&Path, Option<SlotCrop>),
) -> Result<Pair, String> {
    if light.1.is_none() && dark.1.is_none() {
        return library
            .add(name, light.0, dark.0)
            .map_err(|e| e.to_string());
    }
    let template = glib::tmp_dir().join("duality-crop-XXXXXX");
    let tmp = glib::mkdtemp(&template).ok_or_else(|| {
        format!(
            "Couldn't create a temporary folder in {}",
            glib::tmp_dir().display()
        )
    })?;
    let result = (|| {
        // Separate subfolders: the two files may share a name.
        let bake = |(path, crop): (&Path, Option<SlotCrop>), sub: &str| match crop {
            Some(c) => crop::crop_to_file(path, c.rect, &tmp.join(sub))
                .map(Some)
                .map_err(|e| e.to_string()),
            None => Ok(None),
        };
        let light_baked = bake(light, "light")?;
        let dark_baked = bake(dark, "dark")?;
        library
            .add_with_sources(
                name,
                new_image(light, light_baked.as_deref()),
                new_image(dark, dark_baked.as_deref()),
            )
            .map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}
