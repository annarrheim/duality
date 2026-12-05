//! A tiny fake desktop preview: a wallpaper with a top bar, a window and a dock.

use adw::subclass::prelude::ObjectSubclassIsExt;
use gtk::prelude::*;
use gtk::{gdk, glib};

mod imp {
    use gtk::glib;
    use gtk::subclass::prelude::*;

    #[derive(Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/annarrheim/Duality/ui/mini-desktop.ui")]
    pub struct MiniDesktop {
        #[template_child]
        pub picture: TemplateChild<gtk::Picture>,
        #[template_child]
        pub missing_icon: TemplateChild<gtk::Image>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for MiniDesktop {
        const NAME: &'static str = "DualityMiniDesktop";
        type Type = super::MiniDesktop;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for MiniDesktop {}
    impl WidgetImpl for MiniDesktop {}
    impl BoxImpl for MiniDesktop {}
}

glib::wrapper! {
    pub struct MiniDesktop(ObjectSubclass<imp::MiniDesktop>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl MiniDesktop {
    pub fn new() -> Self {
        glib::Object::new()
    }

    /// Sets the wallpaper shown behind the decorations.
    pub fn set_texture(&self, texture: Option<&gdk::Texture>) {
        self.imp().picture.set_paintable(texture);
    }

    /// Shows a "missing image" placeholder instead of the wallpaper.
    pub fn set_missing(&self, missing: bool) {
        let imp = self.imp();
        if missing {
            imp.picture.set_paintable(None::<&gdk::Paintable>);
            self.add_css_class("mini-missing");
        } else {
            self.remove_css_class("mini-missing");
        }
        imp.picture.set_visible(!missing);
        imp.missing_icon.set_visible(missing);
    }
}

impl Default for MiniDesktop {
    fn default() -> Self {
        Self::new()
    }
}
