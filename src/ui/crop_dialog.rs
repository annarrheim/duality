//! The Crop dialog: drag a fixed-ratio box over an image and report the chosen rectangle.

use adw::prelude::*;
use adw::subclass::prelude::ObjectSubclassIsExt;
use gtk::{gdk, glib};

use duality::core::crop::{Ratio, Rect};

use super::crop_area::CropArea;

mod imp {
    use std::cell::OnceCell;
    use std::sync::OnceLock;

    use adw::prelude::AdwDialogExt;
    use adw::subclass::prelude::*;
    use glib::prelude::{ObjectExt, StaticType};
    use glib::subclass::Signal;
    use gtk::glib;

    use super::CropArea;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/annarrheim/Duality/ui/crop-dialog.ui")]
    pub struct CropDialog {
        #[template_child]
        pub content: TemplateChild<gtk::Box>,
        pub area: OnceCell<CropArea>,
    }

    #[gtk::template_callbacks]
    impl CropDialog {
        #[template_callback]
        fn on_cancel(&self) {
            self.obj().close();
        }

        #[template_callback]
        fn on_reset(&self) {
            if let Some(area) = self.area.get() {
                area.reset();
            }
        }

        #[template_callback]
        fn on_crop(&self) {
            if let Some(area) = self.area.get() {
                let r = area.rect();
                self.obj()
                    .emit_by_name::<()>("cropped", &[&r.x, &r.y, &r.w, &r.h]);
            }
            self.obj().close();
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for CropDialog {
        const NAME: &'static str = "DualityCropDialog";
        type Type = super::CropDialog;
        type ParentType = adw::Dialog;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for CropDialog {
        fn signals() -> &'static [Signal] {
            static SIGNALS: OnceLock<Vec<Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| {
                vec![
                    Signal::builder("cropped")
                        .param_types([
                            i32::static_type(),
                            i32::static_type(),
                            i32::static_type(),
                            i32::static_type(),
                        ])
                        .build(),
                ]
            })
        }
    }
    impl WidgetImpl for CropDialog {}
    impl AdwDialogImpl for CropDialog {}
}

glib::wrapper! {
    pub struct CropDialog(ObjectSubclass<imp::CropDialog>)
        @extends adw::Dialog, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

// Task 5 (the New Pair dialog) is the first caller.
#[allow(dead_code)]
impl CropDialog {
    pub fn new(texture: &gdk::Texture, ratio: Ratio, initial: Option<Rect>) -> Self {
        let dialog: Self = glib::Object::new();
        let area = CropArea::new(texture, ratio, initial);
        area.set_hexpand(true);
        area.set_vexpand(true);
        let imp = dialog.imp();
        imp.content.append(&area);
        let _ = imp.area.set(area);
        dialog
    }

    /// Runs `f` with the chosen rectangle (image pixels) when Crop is pressed.
    pub fn connect_cropped<F: Fn(&Self, Rect) + 'static>(&self, f: F) -> glib::SignalHandlerId {
        self.connect_closure(
            "cropped",
            false,
            glib::closure_local!(move |dialog: &Self, x: i32, y: i32, w: i32, h: i32| {
                f(dialog, Rect { x, y, w, h });
            }),
        )
    }
}
