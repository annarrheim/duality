//! Split light/dark thumbnail widget and thumbnail cache (S04 T2).

#![allow(clippy::cast_precision_loss, clippy::wildcard_imports)] // pixel sizes are far below 2^23; imp uses super::*

use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use duality::core::library::Pair;
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, gdk_pixbuf, gio, graphene, gsk};

/// Target thumbnail width in pixels.
const THUMB_WIDTH: i32 = 400;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct SplitThumbnail {
        pub light: RefCell<Option<gdk::Texture>>,
        pub dark: RefCell<Option<gdk::Texture>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for SplitThumbnail {
        const NAME: &'static str = "DualitySplitThumbnail";
        type Type = super::SplitThumbnail;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for SplitThumbnail {}

    impl WidgetImpl for SplitThumbnail {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let w = widget.width() as f32;
            let h = widget.height() as f32;
            if w <= 0.0 || h <= 0.0 {
                return;
            }
            let light = self.light.borrow();
            let dark = self.dark.borrow();
            if light.is_none() && dark.is_none() {
                return;
            }

            snapshot.push_clip(&graphene::Rect::new(0.0, 0.0, w, h));
            if let Some(texture) = light.as_ref() {
                append_cover(snapshot, texture, w, h);
            }
            if let Some(texture) = dark.as_ref() {
                let builder = gsk::PathBuilder::new();
                builder.move_to(0.0, h);
                builder.line_to(w, h);
                builder.line_to(w, 0.0);
                builder.close();
                let path = builder.to_path();
                snapshot.push_fill(&path, gsk::FillRule::Winding);
                append_cover(snapshot, texture, w, h);
                snapshot.pop();
            }
            snapshot.pop();
        }
    }
}

/// Draws `texture` scaled to fill a `w` x `h` area, centered and cropped.
fn append_cover(snapshot: &gtk::Snapshot, texture: &gdk::Texture, w: f32, h: f32) {
    let tw = texture.width() as f32;
    let th = texture.height() as f32;
    if tw <= 0.0 || th <= 0.0 {
        return;
    }
    let scale = (w / tw).max(h / th);
    let (dw, dh) = (tw * scale, th * scale);
    snapshot.append_texture(
        texture,
        &graphene::Rect::new((w - dw) / 2.0, (h - dh) / 2.0, dw, dh),
    );
}

glib::wrapper! {
    /// Shows a light image with a dark image in its lower-right triangle.
    pub struct SplitThumbnail(ObjectSubclass<imp::SplitThumbnail>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl SplitThumbnail {
    pub fn new() -> Self {
        glib::Object::new()
    }

    pub fn set_textures(&self, light: Option<&gdk::Texture>, dark: Option<&gdk::Texture>) {
        let imp = self.imp();
        imp.light.replace(light.cloned());
        imp.dark.replace(dark.cloned());
        self.queue_draw();
    }
}

impl Default for SplitThumbnail {
    fn default() -> Self {
        Self::new()
    }
}

/// Plain pixel data produced by the worker thread.
struct DecodedImage {
    width: i32,
    height: i32,
    rowstride: usize,
    has_alpha: bool,
    bytes: Vec<u8>,
}

fn decode_scaled(path: &Path) -> Result<DecodedImage, String> {
    let pixbuf = gdk_pixbuf::Pixbuf::from_file_at_scale(path, THUMB_WIDTH, -1, true)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(DecodedImage {
        width: pixbuf.width(),
        height: pixbuf.height(),
        rowstride: usize::try_from(pixbuf.rowstride()).map_err(|e| e.to_string())?,
        has_alpha: pixbuf.has_alpha(),
        bytes: pixbuf.read_pixel_bytes().to_vec(),
    })
}

fn to_texture(img: DecodedImage) -> gdk::Texture {
    let format = if img.has_alpha {
        gdk::MemoryFormat::R8g8b8a8
    } else {
        gdk::MemoryFormat::R8g8b8
    };
    gdk::MemoryTexture::new(
        img.width,
        img.height,
        format,
        &glib::Bytes::from_owned(img.bytes),
        img.rowstride,
    )
    .upcast()
}

/// Starts decoding immediately (not on first poll), so two calls run in parallel.
fn decode_texture(path: PathBuf) -> impl Future<Output = Result<gdk::Texture, String>> {
    let handle = gio::spawn_blocking(move || decode_scaled(&path));
    async move {
        handle
            .await
            .map_err(|_| "thumbnail decoding task failed".to_string())?
            .map(to_texture)
    }
}

type Textures = (gdk::Texture, gdk::Texture);
type LoadResult = Result<Textures, String>;

/// A decode shared by every caller asking for the same pair.
#[derive(Default)]
struct Flight {
    result: RefCell<Option<LoadResult>>,
    wakers: RefCell<Vec<Waker>>,
}

struct WaitFlight(Rc<Flight>);

impl Future for WaitFlight {
    type Output = LoadResult;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<LoadResult> {
        if let Some(result) = self.0.result.borrow().clone() {
            return Poll::Ready(result);
        }
        self.0.wakers.borrow_mut().push(cx.waker().clone());
        Poll::Pending
    }
}

#[derive(Default)]
struct CacheState {
    done: HashMap<String, Textures>,
    in_flight: HashMap<String, Rc<Flight>>,
}

/// Cache of decoded thumbnails keyed by pair id. Cheap to clone.
#[derive(Clone, Default)]
pub struct ThumbnailCache {
    inner: Rc<RefCell<CacheState>>,
}

impl ThumbnailCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, id: &str) -> Option<Textures> {
        self.inner.borrow().done.get(id).cloned()
    }

    pub async fn load(&self, pair: &Pair) -> LoadResult {
        if let Some(hit) = self.get(pair.id()) {
            return Ok(hit);
        }
        let existing = self.inner.borrow().in_flight.get(pair.id()).cloned();
        if let Some(flight) = existing {
            return WaitFlight(flight).await;
        }
        let flight = Rc::new(Flight::default());
        self.inner
            .borrow_mut()
            .in_flight
            .insert(pair.id().to_string(), flight.clone());

        // Start both decodes before awaiting so they run in parallel.
        let light = decode_texture(pair.light_path());
        let dark = decode_texture(pair.dark_path());
        let (light, dark) = (light.await, dark.await);
        let result = light.and_then(|l| dark.map(|d| (l, d)));

        {
            let mut state = self.inner.borrow_mut();
            // Only store the result if `remove` did not drop this flight meanwhile.
            let still_current = state
                .in_flight
                .get(pair.id())
                .is_some_and(|f| Rc::ptr_eq(f, &flight));
            if still_current {
                state.in_flight.remove(pair.id());
                if let Ok(textures) = &result {
                    state.done.insert(pair.id().to_string(), textures.clone());
                }
            }
        }
        flight.result.replace(Some(result.clone()));
        for waker in flight.wakers.take() {
            waker.wake();
        }
        result
    }

    /// Loads both images of `pair`, reporting each one separately. A complete pair is cached.
    pub async fn load_each(
        &self,
        pair: &Pair,
    ) -> (Result<gdk::Texture, String>, Result<gdk::Texture, String>) {
        if let Some((light, dark)) = self.get(pair.id()) {
            return (Ok(light), Ok(dark));
        }
        // Start both decodes before awaiting so they run in parallel.
        let light = decode_texture(pair.light_path());
        let dark = decode_texture(pair.dark_path());
        let (light, dark) = (light.await, dark.await);
        if let (Ok(l), Ok(d)) = (&light, &dark) {
            self.inner
                .borrow_mut()
                .done
                .insert(pair.id().to_string(), (l.clone(), d.clone()));
        }
        (light, dark)
    }

    pub fn remove(&self, id: &str) {
        let mut state = self.inner.borrow_mut();
        state.done.remove(id);
        state.in_flight.remove(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_image(dir: &Path, name: &str, kind: &str) -> PathBuf {
        let pixbuf = gdk_pixbuf::Pixbuf::new(gdk_pixbuf::Colorspace::Rgb, false, 8, 1600, 900)
            .expect("pixbuf");
        pixbuf.fill(0x3366_99ff);
        let path = dir.join(name);
        pixbuf.savev(&path, kind, &[]).expect("save");
        path
    }

    #[test]
    fn decode_scaled_gives_400_px_wide_jpeg_and_png() {
        let dir = tempfile::tempdir().unwrap();
        for (name, kind) in [("a.jpg", "jpeg"), ("a.png", "png")] {
            let path = write_image(dir.path(), name, kind);
            let img = decode_scaled(&path).unwrap();
            assert_eq!(img.width, 400, "{name}");
            assert_eq!(img.height, 225, "{name}");
        }
    }

    type Each = (Result<gdk::Texture, String>, Result<gdk::Texture, String>);

    fn run_load_each(cache: &ThumbnailCache, pair: &Pair) -> Each {
        let ctx = glib::MainContext::new();
        ctx.with_thread_default(|| ctx.block_on(cache.load_each(pair)))
            .unwrap()
    }

    fn make_pair(dir: &Path) -> Pair {
        let light = write_image(dir, "a.png", "png");
        let dark = write_image(dir, "b.png", "png");
        let lib = duality::core::library::Library::open(dir.join("lib")).unwrap();
        lib.add("x", &light, &dark).unwrap()
    }

    #[test]
    fn load_each_reports_each_image_separately() {
        let dir = tempfile::tempdir().unwrap();
        let pair = make_pair(dir.path());
        std::fs::remove_file(pair.dark_path()).unwrap();
        let cache = ThumbnailCache::new();
        let (light, dark) = run_load_each(&cache, &pair);
        assert!(light.is_ok());
        assert!(dark.is_err());
    }

    #[test]
    fn load_each_stores_only_complete_pairs() {
        let dir = tempfile::tempdir().unwrap();
        let pair = make_pair(dir.path());
        let cache = ThumbnailCache::new();
        let (light, dark) = run_load_each(&cache, &pair);
        assert!(light.is_ok() && dark.is_ok());
        assert!(cache.get(pair.id()).is_some());

        cache.remove(pair.id());
        std::fs::remove_file(pair.light_path()).unwrap();
        let (light, dark) = run_load_each(&cache, &pair);
        assert!(light.is_err() && dark.is_ok());
        assert!(cache.get(pair.id()).is_none());
    }

    #[test]
    fn decode_scaled_reports_errors() {
        let dir = tempfile::tempdir().unwrap();
        assert!(decode_scaled(&dir.path().join("missing.png")).is_err());
    }
}
