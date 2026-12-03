//! A library pair wrapped as a `GObject` for use in list models.

use adw::subclass::prelude::*;
use gtk::glib;

use duality::core::library::Pair;

mod imp {
    use std::cell::{Cell, OnceCell, RefCell};

    use adw::subclass::prelude::*;
    use gtk::glib;
    use gtk::glib::prelude::*;

    use duality::core::library::Pair;

    #[derive(Debug, Default, glib::Properties)]
    #[properties(wrapper_type = super::PairObject)]
    pub struct PairObject {
        pub pair: OnceCell<Pair>,
        #[property(get)]
        pub id: RefCell<String>,
        #[property(get)]
        pub name: RefCell<String>,
        #[property(get, set)]
        pub applied: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PairObject {
        const NAME: &'static str = "DualityPairObject";
        type Type = super::PairObject;
    }

    #[glib::derived_properties]
    impl ObjectImpl for PairObject {}
}

glib::wrapper! {
    pub struct PairObject(ObjectSubclass<imp::PairObject>);
}

#[allow(dead_code)] // used from S04 T4
impl PairObject {
    pub fn new(pair: Pair, applied: bool) -> Self {
        let obj: Self = glib::Object::builder().property("applied", applied).build();
        let imp = obj.imp();
        imp.id.replace(pair.id().to_owned());
        imp.name.replace(pair.name().to_owned());
        imp.pair
            .set(pair)
            .expect("the pair is set once, right after construction");
        obj
    }

    /// A clone of the wrapped pair.
    pub fn pair(&self) -> Pair {
        self.imp()
            .pair
            .get()
            .cloned()
            .expect("the pair is set in `new`")
    }
}
