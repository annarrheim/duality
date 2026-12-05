//! The crop box editor: the image drawn letterboxed, a box locked to a ratio
//! that moves and resizes by its corners, and the outside of the box dimmed.
//!
//! All geometry is done by `core::crop`. This widget only turns pointer and
//! key events into calls to it.

use adw::subclass::prelude::ObjectSubclassIsExt;
use duality::core::crop::{self, Corner, Ratio, Rect};
use gtk::prelude::*;
use gtk::{gdk, glib};

/// Distance in widget pixels from a corner that still grabs it.
const CORNER_HIT: f64 = 16.0;
/// Smallest corner hit distance, so tiny boxes still have usable corners.
const MIN_CORNER_HIT: f64 = 6.0;
/// Side of the corner handle squares, in widget pixels.
const HANDLE_SIDE: f32 = 10.0;
/// Width of the box border, in widget pixels.
const BORDER_WIDTH: f32 = 2.0;
/// Box step for Shift+arrows and for `+`/`-`, in image pixels.
const BIG_STEP: i32 = 10;

/// What a drag started on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DragMode {
    Move,
    Resize(Corner),
}

mod imp {
    use std::cell::{Cell, RefCell};

    use duality::core::crop::{DEFAULT_RATIO, Ratio, Rect};
    use gtk::subclass::prelude::*;
    use gtk::{gdk, glib, graphene, gsk, prelude::*};

    use super::{BORDER_WIDTH, DragMode, HANDLE_SIDE};

    pub struct CropArea {
        pub texture: RefCell<Option<gdk::Texture>>,
        pub ratio: Cell<Ratio>,
        pub rect: Cell<Rect>,
        /// The drag in progress and the box when it started.
        pub(super) drag: Cell<Option<(DragMode, Rect)>>,
    }

    impl Default for CropArea {
        fn default() -> Self {
            Self {
                texture: RefCell::default(),
                ratio: Cell::new(DEFAULT_RATIO),
                rect: Cell::new(Rect {
                    x: 0,
                    y: 0,
                    w: 1,
                    h: 1,
                }),
                drag: Cell::default(),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for CropArea {
        const NAME: &'static str = "DualityCropArea";
        type Type = super::CropArea;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_accessible_role(gtk::AccessibleRole::Group);
        }
    }

    impl ObjectImpl for CropArea {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup();
        }
    }

    impl WidgetImpl for CropArea {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::ConstantSize
        }

        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            match orientation {
                gtk::Orientation::Horizontal => (320, 640, -1, -1),
                _ => (180, 360, -1, -1),
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let Some(texture) = self.texture.borrow().clone() else {
                return;
            };
            let obj = self.obj();
            let Some((ox, oy, scale)) = obj.layout() else {
                return;
            };
            #[allow(clippy::cast_possible_truncation)]
            let (ox, oy, scale) = (ox as f32, oy as f32, scale as f32);
            #[allow(clippy::cast_precision_loss)]
            let (iw, ih) = (
                texture.width() as f32 * scale,
                texture.height() as f32 * scale,
            );
            snapshot.append_scaled_texture(
                &texture,
                gsk::ScalingFilter::Trilinear,
                &graphene::Rect::new(ox, oy, iw, ih),
            );

            let r = self.rect.get();
            #[allow(clippy::cast_precision_loss)]
            let (bx, by, bw, bh) = (
                ox + r.x as f32 * scale,
                oy + r.y as f32 * scale,
                r.w as f32 * scale,
                r.h as f32 * scale,
            );

            // Dim the image outside the box with four rects around it.
            let dim = gdk::RGBA::new(0.0, 0.0, 0.0, 0.5);
            let (img_right, img_bottom) = (ox + iw, oy + ih);
            let (box_right, box_bottom) = (bx + bw, by + bh);
            for (x, y, w, h) in [
                (ox, oy, iw, by - oy),
                (ox, box_bottom, iw, img_bottom - box_bottom),
                (ox, by, bx - ox, bh),
                (box_right, by, img_right - box_right, bh),
            ] {
                if w > 0.0 && h > 0.0 {
                    snapshot.append_color(&dim, &graphene::Rect::new(x, y, w, h));
                }
            }

            let width = if obj.has_focus() {
                BORDER_WIDTH + 1.0
            } else {
                BORDER_WIDTH
            };
            let white = gdk::RGBA::new(1.0, 1.0, 1.0, 0.9);
            snapshot.append_border(
                &gsk::RoundedRect::from_rect(graphene::Rect::new(bx, by, bw, bh), 0.0),
                &[width; 4],
                &[white; 4],
            );

            let half = HANDLE_SIDE / 2.0;
            for (cx, cy) in [
                (bx, by),
                (box_right, by),
                (bx, box_bottom),
                (box_right, box_bottom),
            ] {
                snapshot.append_color(
                    &white,
                    &graphene::Rect::new(cx - half, cy - half, HANDLE_SIDE, HANDLE_SIDE),
                );
            }
        }
    }
}

glib::wrapper! {
    pub struct CropArea(ObjectSubclass<imp::CropArea>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl CropArea {
    pub fn new(texture: &gdk::Texture, ratio: Ratio, initial: Option<Rect>) -> Self {
        let obj: Self = glib::Object::new();
        let imp = obj.imp();
        imp.texture.replace(Some(texture.clone()));
        imp.ratio.set(ratio);
        let img = obj.image_size();
        let rect = match initial {
            Some(r) if r.w >= 1 && r.h >= 1 && r.w <= img.0 && r.h <= img.1 => {
                r.translated(0, 0, img)
            }
            _ => crop::fit_rect(img, ratio),
        };
        imp.rect.set(rect);
        obj
    }

    /// The current box, in image pixels.
    pub fn rect(&self) -> Rect {
        self.imp().rect.get()
    }

    /// Resets the box to `fit_rect`.
    pub fn reset(&self) {
        let imp = self.imp();
        imp.rect
            .set(crop::fit_rect(self.image_size(), imp.ratio.get()));
        self.queue_draw();
    }
}

impl CropArea {
    fn setup(&self) {
        self.set_focusable(true);
        self.set_hexpand(true);
        self.set_vexpand(true);
        self.update_property(&[
            gtk::accessible::Property::Label("Crop area"),
            gtk::accessible::Property::Description(
                "Drag the box to move it or a corner to resize it. \
                 Arrow keys move the box, Shift moves it faster, plus and minus resize it.",
            ),
        ]);

        let drag = gtk::GestureDrag::new();
        drag.set_button(gdk::BUTTON_PRIMARY);
        drag.connect_drag_begin(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            move |gesture, x, y| {
                obj.grab_focus();
                match obj.hit_test(x, y) {
                    Some(mode) => obj.imp().drag.set(Some((mode, obj.rect()))),
                    None => {
                        gesture.set_state(gtk::EventSequenceState::Denied);
                    }
                }
            }
        ));
        drag.connect_drag_update(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            move |_, dx, dy| obj.drag_to(dx, dy)
        ));
        drag.connect_drag_end(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            move |_, dx, dy| {
                obj.drag_to(dx, dy);
                obj.imp().drag.set(None);
            }
        ));
        self.add_controller(drag);

        let motion = gtk::EventControllerMotion::new();
        motion.connect_motion(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            move |_, x, y| {
                if obj.imp().drag.get().is_some() {
                    return;
                }
                let cursor = match obj.hit_test(x, y) {
                    Some(DragMode::Move) => Some("move"),
                    Some(DragMode::Resize(Corner::TopLeft | Corner::BottomRight)) => {
                        Some("nwse-resize")
                    }
                    Some(DragMode::Resize(Corner::TopRight | Corner::BottomLeft)) => {
                        Some("nesw-resize")
                    }
                    None => None,
                };
                obj.set_cursor_from_name(cursor);
            }
        ));
        self.add_controller(motion);

        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, state| obj.on_key(key, state)
        ));
        self.add_controller(keys);

        let focus = gtk::EventControllerFocus::new();
        focus.connect_enter(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            move |_| obj.queue_draw()
        ));
        focus.connect_leave(glib::clone!(
            #[weak(rename_to = obj)]
            self,
            move |_| obj.queue_draw()
        ));
        self.add_controller(focus);
    }

    /// The image size in pixels, each side at least 1.
    fn image_size(&self) -> (i32, i32) {
        self.imp()
            .texture
            .borrow()
            .as_ref()
            .map_or((1, 1), |t| (t.width().max(1), t.height().max(1)))
    }

    /// Where the image is drawn: `(x offset, y offset, widget px per image px)`.
    /// `None` while the widget has no size.
    fn layout(&self) -> Option<(f64, f64, f64)> {
        let (w, h) = (f64::from(self.width()), f64::from(self.height()));
        let (iw, ih) = self.image_size();
        let (iw, ih) = (f64::from(iw), f64::from(ih));
        let scale = (w / iw).min(h / ih);
        if scale <= 0.0 || !scale.is_finite() {
            return None;
        }
        Some(((w - iw * scale) / 2.0, (h - ih * scale) / 2.0, scale))
    }

    /// What a press at widget point `(x, y)` would grab.
    fn hit_test(&self, x: f64, y: f64) -> Option<DragMode> {
        let (ox, oy, scale) = self.layout()?;
        let r = self.rect();
        let left = ox + f64::from(r.x) * scale;
        let top = oy + f64::from(r.y) * scale;
        let right = left + f64::from(r.w) * scale;
        let bottom = top + f64::from(r.h) * scale;

        hit_rect((left, top, right, bottom), x, y)
    }

    /// Applies a drag of `(dx, dy)` widget px from the start of the gesture.
    fn drag_to(&self, dx: f64, dy: f64) {
        let imp = self.imp();
        let Some((mode, start)) = imp.drag.get() else {
            return;
        };
        let Some((_, _, scale)) = self.layout() else {
            return;
        };
        #[allow(clippy::cast_possible_truncation)]
        let (dx, dy) = ((dx / scale).round() as i32, (dy / scale).round() as i32);
        let img = self.image_size();
        let rect = match mode {
            DragMode::Move => start.translated(dx, dy, img),
            DragMode::Resize(corner) => start.resized(corner, dx, dy, imp.ratio.get(), img),
        };
        self.set_rect(rect);
    }

    fn set_rect(&self, rect: Rect) {
        if self.imp().rect.replace(rect) != rect {
            self.queue_draw();
        }
    }

    fn on_key(&self, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        let step = if state.contains(gdk::ModifierType::SHIFT_MASK) {
            BIG_STEP
        } else {
            1
        };
        let img = self.image_size();
        let ratio = self.imp().ratio.get();
        let r = self.rect();
        let rect = match key {
            gdk::Key::Left | gdk::Key::KP_Left => r.translated(-step, 0, img),
            gdk::Key::Right | gdk::Key::KP_Right => r.translated(step, 0, img),
            gdk::Key::Up | gdk::Key::KP_Up => r.translated(0, -step, img),
            gdk::Key::Down | gdk::Key::KP_Down => r.translated(0, step, img),
            gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => {
                r.resized(Corner::BottomRight, BIG_STEP, BIG_STEP, ratio, img)
            }
            gdk::Key::minus | gdk::Key::underscore | gdk::Key::KP_Subtract => {
                r.resized(Corner::BottomRight, -BIG_STEP, -BIG_STEP, ratio, img)
            }
            _ => return glib::Propagation::Proceed,
        };
        self.set_rect(rect);
        glib::Propagation::Stop
    }
}

/// What a press at `(x, y)` grabs on a box `(left, top, right, bottom)`, all in
/// widget pixels. The corner zones shrink on small boxes so the middle still moves.
fn hit_rect(rect: (f64, f64, f64, f64), x: f64, y: f64) -> Option<DragMode> {
    let (left, top, right, bottom) = rect;
    let shorter = (right - left).min(bottom - top);
    let radius = CORNER_HIT.min(shorter / 3.0).max(MIN_CORNER_HIT);
    let corner = [
        (Corner::TopLeft, left, top),
        (Corner::TopRight, right, top),
        (Corner::BottomLeft, left, bottom),
        (Corner::BottomRight, right, bottom),
    ]
    .into_iter()
    .map(|(c, cx, cy)| (c, (x - cx).hypot(y - cy)))
    .filter(|&(_, d)| d <= radius)
    .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((c, _)) = corner {
        return Some(DragMode::Resize(c));
    }
    (x >= left && x <= right && y >= top && y <= bottom).then_some(DragMode::Move)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_resize_on_a_big_box() {
        let r = (0.0, 0.0, 200.0, 200.0);
        assert_eq!(
            hit_rect(r, 5.0, 5.0),
            Some(DragMode::Resize(Corner::TopLeft))
        );
        assert_eq!(hit_rect(r, 100.0, 100.0), Some(DragMode::Move));
        assert_eq!(hit_rect(r, 300.0, 100.0), None);
    }

    #[test]
    fn middle_of_a_small_box_still_moves() {
        let r = (100.0, 100.0, 124.0, 124.0);
        assert_eq!(hit_rect(r, 112.0, 112.0), Some(DragMode::Move));
        assert_eq!(
            hit_rect(r, 101.0, 101.0),
            Some(DragMode::Resize(Corner::TopLeft))
        );
    }
}
