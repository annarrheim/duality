//! Helpers shared by the crop flows of the New Pair dialog and the details window.

use adw::prelude::*;
use gtk::{gdk, gdk_pixbuf, glib};
use std::path::Path;

use duality::core::crop::{self, DEFAULT_RATIO, Ratio};

/// The aspect ratio of the monitor showing `widget`, else of the first
/// monitor, else [`DEFAULT_RATIO`].
pub(super) fn screen_ratio(widget: &impl IsA<gtk::Widget>) -> Ratio {
    let display = widget.display();
    let monitor = widget
        .root()
        .and_then(|root| root.surface())
        .and_then(|surface| display.monitor_at_surface(&surface))
        .or_else(|| display.monitors().item(0).and_downcast::<gdk::Monitor>());
    monitor
        .and_then(|monitor| {
            let geometry = monitor.geometry();
            let w = u32::try_from(geometry.width()).ok().filter(|&w| w > 0)?;
            let h = u32::try_from(geometry.height()).ok().filter(|&h| h > 0)?;
            Some((w, h))
        })
        .unwrap_or(DEFAULT_RATIO)
}

/// Decoded 8-bit RGB(A) pixels. Unlike a `Pixbuf`, they can cross threads.
#[derive(Clone)]
pub(super) struct Pixels {
    bytes: glib::Bytes,
    pub(super) width: i32,
    pub(super) height: i32,
    rowstride: i32,
    has_alpha: bool,
}

impl Pixels {
    /// Decodes `path` with its embedded orientation applied.
    pub(super) fn load(path: &Path) -> Result<Self, crop::CropError> {
        Ok(Self::from_pixbuf(&crop::load_oriented(path)?))
    }

    pub(super) fn from_pixbuf(pixbuf: &gdk_pixbuf::Pixbuf) -> Self {
        Self {
            bytes: pixbuf.read_pixel_bytes(),
            width: pixbuf.width(),
            height: pixbuf.height(),
            rowstride: pixbuf.rowstride(),
            has_alpha: pixbuf.has_alpha(),
        }
    }

    pub(super) fn size(&self) -> (i32, i32) {
        (self.width, self.height)
    }

    /// A pixbuf sharing these pixels.
    pub(super) fn pixbuf(&self) -> gdk_pixbuf::Pixbuf {
        gdk_pixbuf::Pixbuf::from_bytes(
            &self.bytes,
            gdk_pixbuf::Colorspace::Rgb,
            self.has_alpha,
            8,
            self.width,
            self.height,
            self.rowstride,
        )
    }

    /// A texture sharing these pixels. Built here rather than with the
    /// deprecated `gdk::Texture::for_pixbuf`.
    pub(super) fn texture(&self) -> gdk::Texture {
        let format = if self.has_alpha {
            gdk::MemoryFormat::R8g8b8a8
        } else {
            gdk::MemoryFormat::R8g8b8
        };
        gdk::MemoryTexture::new(
            self.width,
            self.height,
            format,
            &self.bytes,
            usize::try_from(self.rowstride).unwrap_or_default(),
        )
        .upcast()
    }
}
