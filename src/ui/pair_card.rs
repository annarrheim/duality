//! A gallery card showing a pair's split thumbnail, name and applied badge.

use adw::subclass::prelude::ObjectSubclassIsExt;
use gtk::glib;
use gtk::prelude::*;

use super::pair_object::PairObject;
use super::thumbnail::ThumbnailCache;

mod imp {
    use std::cell::RefCell;

    use gtk::glib;
    use gtk::prelude::*;
    use gtk::subclass::prelude::*;

    use crate::ui::thumbnail::SplitThumbnail;

    #[derive(Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/annarrheim/Duality/ui/pair-card.ui")]
    pub struct PairCard {
        #[template_child]
        pub thumbnail: TemplateChild<SplitThumbnail>,
        #[template_child]
        pub thumb_stack: TemplateChild<gtk::Stack>,
        #[template_child]
        pub remove_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub badge: TemplateChild<gtk::Label>,
        #[template_child]
        pub name_label: TemplateChild<gtk::Label>,
        pub current_id: RefCell<Option<String>>,
        pub current_object: RefCell<Option<super::PairObject>>,
        pub binding: RefCell<Option<glib::Binding>>,
        pub name_binding: RefCell<Option<glib::Binding>>,
        pub changed_handler: RefCell<Option<glib::SignalHandlerId>>,
        pub cache: RefCell<Option<crate::ui::thumbnail::ThumbnailCache>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PairCard {
        const NAME: &'static str = "DualityPairCard";
        type Type = super::PairCard;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            SplitThumbnail::ensure_type();
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for PairCard {
        fn constructed(&self) {
            self.parent_constructed();
            let card = self.obj().downgrade();
            self.remove_button.connect_clicked(move |_| {
                let Some(card) = card.upgrade() else {
                    return;
                };
                let id = card.imp().current_id.borrow().clone();
                if let Some(id) = id {
                    // Errors only if the card is outside a window; nothing to do then.
                    let _ = card.activate_action("win.remove-pair", Some(&id.to_variant()));
                }
            });
        }
    }
    impl WidgetImpl for PairCard {}
    impl BoxImpl for PairCard {}
}

glib::wrapper! {
    pub struct PairCard(ObjectSubclass<imp::PairCard>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl PairCard {
    pub fn new() -> Self {
        glib::Object::new()
    }

    pub fn bind(&self, obj: &PairObject, cache: &ThumbnailCache) {
        let imp = self.imp();
        self.unbind();
        let binding = obj
            .bind_property("applied", &*imp.badge, "visible")
            .sync_create()
            .build();
        imp.binding.replace(Some(binding));
        let name_binding = obj
            .bind_property("name", &*imp.name_label, "label")
            .sync_create()
            .build();
        imp.name_binding.replace(Some(name_binding));
        let id = obj.id();
        imp.current_id.replace(Some(id.clone()));
        imp.current_object.replace(Some(obj.clone()));

        imp.cache.replace(Some(cache.clone()));
        let card = self.downgrade();
        let handler = obj.connect_closure(
            "pair-changed",
            false,
            glib::closure_local!(move |_obj: PairObject| {
                if let Some(card) = card.upgrade() {
                    card.load_thumbnail();
                }
            }),
        );
        imp.changed_handler.replace(Some(handler));
        self.load_thumbnail();
    }

    /// Shows the bound pair's thumbnail, from the cache or by decoding it off the main thread.
    fn load_thumbnail(&self) {
        let imp = self.imp();
        let (Some(bound), Some(cache)) = (
            imp.current_object.borrow().clone(),
            imp.cache.borrow().clone(),
        ) else {
            return;
        };
        if let Some((light, dark)) = cache.get(&bound.id()) {
            imp.thumbnail.set_textures(Some(&light), Some(&dark));
            imp.thumb_stack.set_visible_child_name("thumbnail");
            return;
        }
        let card = self.clone();
        let pair = bound.pair();
        glib::spawn_future_local(async move {
            let result = cache.load(&pair).await;
            let imp = card.imp();
            let same = imp.current_object.borrow().as_ref() == Some(&bound) && {
                let now = bound.pair();
                now.manifest.light.file == pair.manifest.light.file
                    && now.manifest.dark.file == pair.manifest.dark.file
            };
            if !same {
                return;
            }
            match result {
                Ok((light, dark)) => {
                    imp.thumbnail.set_textures(Some(&light), Some(&dark));
                    imp.thumb_stack.set_visible_child_name("thumbnail");
                }
                Err(_) => imp.thumb_stack.set_visible_child_name("missing"),
            }
        });
    }

    pub fn unbind(&self) {
        let imp = self.imp();
        if let Some(binding) = imp.binding.take() {
            binding.unbind();
        }
        if let Some(binding) = imp.name_binding.take() {
            binding.unbind();
        }
        if let Some(handler) = imp.changed_handler.take()
            && let Some(obj) = imp.current_object.borrow().as_ref()
        {
            obj.disconnect(handler);
        }
        imp.current_id.replace(None);
        imp.current_object.replace(None);
        imp.cache.replace(None);
        imp.thumbnail.set_textures(None, None);
        imp.thumb_stack.set_visible_child_name("thumbnail");
    }
}

impl Default for PairCard {
    fn default() -> Self {
        Self::new()
    }
}
