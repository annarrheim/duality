//! A library pair wrapped as a `GObject` for use in list models.

use adw::subclass::prelude::*;
use gtk::glib;
use gtk::glib::prelude::*;

use duality::core::library::Pair;

mod imp {
    use std::cell::{Cell, RefCell};
    use std::sync::OnceLock;

    use adw::subclass::prelude::*;
    use gtk::glib;
    use gtk::glib::prelude::*;

    use duality::core::library::Pair;

    #[derive(Debug, glib::Properties)]
    #[properties(wrapper_type = super::PairObject)]
    pub struct PairObject {
        pub pair: RefCell<Option<Pair>>,
        #[property(get)]
        pub id: RefCell<String>,
        #[property(get)]
        pub name: RefCell<String>,
        #[property(get, set)]
        pub applied: Cell<bool>,
    }

    impl Default for PairObject {
        fn default() -> Self {
            Self {
                pair: RefCell::new(None),
                id: RefCell::new(String::new()),
                name: RefCell::new(String::new()),
                applied: Cell::new(false),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PairObject {
        const NAME: &'static str = "DualityPairObject";
        type Type = super::PairObject;
    }

    #[glib::derived_properties]
    impl ObjectImpl for PairObject {
        fn signals() -> &'static [glib::subclass::Signal] {
            static SIGNALS: OnceLock<Vec<glib::subclass::Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| vec![glib::subclass::Signal::builder("pair-changed").build()])
        }
    }
}

glib::wrapper! {
    pub struct PairObject(ObjectSubclass<imp::PairObject>);
}

impl PairObject {
    pub fn new(pair: Pair, applied: bool) -> Self {
        let obj: Self = glib::Object::builder().property("applied", applied).build();
        obj.set_pair(pair);
        obj
    }

    /// Replaces the wrapped pair, notifies `id` and `name` listeners and emits `pair-changed`.
    pub fn set_pair(&self, pair: Pair) {
        let imp = self.imp();
        imp.id.replace(pair.id().to_owned());
        imp.name.replace(pair.name().to_owned());
        imp.pair.replace(Some(pair));
        self.notify_id();
        self.notify_name();
        self.emit_by_name::<()>("pair-changed", &[]);
    }

    /// A clone of the wrapped pair.
    pub fn pair(&self) -> Pair {
        self.imp()
            .pair
            .borrow()
            .clone()
            .expect("the pair is set in `new`")
    }
}
