//! Crop geometry for the New Pair dialog: a box locked to the screen's ratio.
//!
//! All sizes are whole pixels of the *oriented* image. The math is done in
//! integers (`i64`, and `i128` for products) so results are exact and never
//! overflow.

use std::path::{Path, PathBuf};

use gdk_pixbuf::Pixbuf;

/// Aspect ratio as `(width, height)`, both > 0.
pub type Ratio = (u32, u32);
/// Ratio used when no monitor is known.
pub const DEFAULT_RATIO: Ratio = (16, 9);
/// Smallest short side of the crop box, in image pixels, for large images.
const MIN_BOX: i32 = 64;

/// A rectangle in whole pixels of the *oriented* image. Invariant: w, h >= 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// A corner of the crop box, used as the resize handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, thiserror::Error)]
pub enum CropError {
    #[error("couldn't read {name}")]
    Unreadable { name: String },
    #[error("the crop area is outside the image")]
    OutOfBounds,
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("couldn't save the cropped image: {0}")]
    Save(String),
}

/// `ratio` as `i64`s. A ratio with a zero side falls back to [`DEFAULT_RATIO`].
fn ratio_i64(ratio: Ratio) -> (i64, i64) {
    let (rw, rh) = if ratio.0 == 0 || ratio.1 == 0 {
        DEFAULT_RATIO
    } else {
        ratio
    };
    (i64::from(rw), i64::from(rh))
}

/// Image size as `i64`s, each side at least 1.
fn img_i64(img: (i32, i32)) -> (i64, i64) {
    (i64::from(img.0.max(1)), i64::from(img.1.max(1)))
}

/// `round(a * num / den)`, halves rounded up. `den` must be > 0.
fn mul_div_round(a: i64, num: i64, den: i64) -> i64 {
    let (p, d) = (i128::from(a) * i128::from(num), i128::from(den));
    narrow((2 * p + d).div_euclid(2 * d))
}

/// `floor(a * num / den)`. `den` must be > 0.
fn mul_div_floor(a: i64, num: i64, den: i64) -> i64 {
    narrow((i128::from(a) * i128::from(num)).div_euclid(i128::from(den)))
}

/// `ceil(a * num / den)`. `den` must be > 0.
fn mul_div_ceil(a: i64, num: i64, den: i64) -> i64 {
    -mul_div_floor(-a, num, den)
}

fn narrow(v: i128) -> i64 {
    i64::try_from(v.clamp(i128::from(i64::MIN), i128::from(i64::MAX))).unwrap_or_default()
}

fn to_i32(v: i64) -> i32 {
    i32::try_from(v.clamp(i64::from(i32::MIN), i64::from(i32::MAX))).unwrap_or_default()
}

/// Pixel size to use as the box's minimum short side for an image: `min(64, shorter side)`.
#[must_use]
pub fn min_side(img: (i32, i32)) -> i32 {
    MIN_BOX.min(img.0.min(img.1)).max(1)
}

/// Largest centered rect of `ratio` that fits in `img_w × img_h`.
///
/// Never smaller than 1 px on either side.
#[must_use]
pub fn fit_rect(img: (i32, i32), ratio: Ratio) -> Rect {
    let (rw, rh) = ratio_i64(ratio);
    let (iw, ih) = img_i64(img);
    let (w, h) = if iw * rh <= ih * rw {
        (iw, mul_div_round(iw, rh, rw).clamp(1, ih))
    } else {
        (mul_div_round(ih, rw, rh).clamp(1, iw), ih)
    };
    Rect {
        x: to_i32((iw - w) / 2),
        y: to_i32((ih - h) / 2),
        w: to_i32(w),
        h: to_i32(h),
    }
}

impl Rect {
    /// Moves by `(dx, dy)`, clamped so the rect stays inside `img`. Size is unchanged.
    #[must_use]
    pub fn translated(self, dx: i32, dy: i32, img: (i32, i32)) -> Rect {
        let (iw, ih) = img_i64(img);
        let max_x = (iw - i64::from(self.w)).max(0);
        let max_y = (ih - i64::from(self.h)).max(0);
        Rect {
            x: to_i32((i64::from(self.x) + i64::from(dx)).clamp(0, max_x)),
            y: to_i32((i64::from(self.y) + i64::from(dy)).clamp(0, max_y)),
            ..self
        }
    }

    /// Drags `corner` by `(dx, dy)` keeping the opposite corner fixed and the ratio exact.
    ///
    /// The larger of the two gestures wins. The result stays inside `img` and
    /// its short side is at least [`min_side`], unless the room between the
    /// fixed corner and the image edges is smaller. `self` must be inside `img`.
    #[must_use]
    pub fn resized(self, corner: Corner, dx: i32, dy: i32, ratio: Ratio, img: (i32, i32)) -> Rect {
        let (rw, rh) = ratio_i64(ratio);
        let (iw, ih) = img_i64(img);
        let (x, y) = (i64::from(self.x), i64::from(self.y));
        let (w, h) = (i64::from(self.w), i64::from(self.h));
        let left = matches!(corner, Corner::TopLeft | Corner::BottomLeft);
        let top = matches!(corner, Corner::TopLeft | Corner::TopRight);

        // The fixed point: the corner opposite to `corner`.
        let ax = if left { x + w } else { x };
        let ay = if top { y + h } else { y };

        // Size wanted by the pointer. Clamping to the image first keeps the
        // products small and doesn't change the result (it's clamped below).
        let (sx, sy) = (if left { -1 } else { 1 }, if top { -1 } else { 1 });
        // The axis the pointer moved further (as a width) wins, so shrinking
        // along one axis works as well as growing.
        let by_x = sx * i64::from(dx);
        let by_y = mul_div_round(sy * i64::from(dy), rw, rh);
        let delta = if by_x.abs() >= by_y.abs() { by_x } else { by_y };
        let wanted = (w + delta).clamp(0, iw);

        // Room between the anchor and the image edges in the grow direction.
        let room_w = (if left { ax } else { iw - ax }).max(1);
        let room_h = (if top { ay } else { ih - ay }).max(1);
        let max_w = room_w.min(mul_div_floor(room_h, rw, rh)).max(1);

        // Minimum short side. The room wins over the minimum so the box never
        // leaves the image.
        let min_short = i64::from(min_side(img));
        let min_w = if rw >= rh {
            mul_div_ceil(min_short, rw, rh)
        } else {
            min_short
        };
        let new_w = wanted.max(min_w).min(max_w);
        // `new_w <= floor(room_h * rw / rh)` keeps this within `room_h`, except
        // when `max_w` was forced up to 1 px.
        let new_h = mul_div_round(new_w, rh, rw).clamp(1, room_h);

        Rect {
            x: to_i32(if left { ax - new_w } else { ax }),
            y: to_i32(if top { ay - new_h } else { ay }),
            w: to_i32(new_w),
            h: to_i32(new_h),
        }
    }
}

fn file_name_lossy(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// Loads `path` with the embedded (EXIF) orientation applied.
///
/// # Errors
/// [`CropError::Unreadable`] if the file can't be decoded.
pub fn load_oriented(path: &Path) -> Result<Pixbuf, CropError> {
    let pixbuf = Pixbuf::from_file(path).map_err(|_| CropError::Unreadable {
        name: file_name_lossy(path),
    })?;
    Ok(pixbuf.apply_embedded_orientation().unwrap_or(pixbuf))
}

/// An independent copy of the `rect` area of `src`.
///
/// # Errors
/// [`CropError::OutOfBounds`] if `rect` isn't inside the pixbuf.
pub fn crop_pixbuf(src: &Pixbuf, rect: Rect) -> Result<Pixbuf, CropError> {
    let inside = rect.w >= 1
        && rect.h >= 1
        && rect.x >= 0
        && rect.y >= 0
        && i64::from(rect.x) + i64::from(rect.w) <= i64::from(src.width())
        && i64::from(rect.y) + i64::from(rect.h) <= i64::from(src.height());
    if !inside {
        return Err(CropError::OutOfBounds);
    }
    src.new_subpixbuf(rect.x, rect.y, rect.w, rect.h)
        .copy()
        .ok_or_else(|| CropError::Save("out of memory".to_owned()))
}

/// The file stem of `src`, or `image` when it has none.
fn source_stem(src: &Path) -> String {
    src.file_stem()
        .map_or_else(|| "image".into(), |s| s.to_string_lossy().into_owned())
}

/// Crops `src` and writes `<dest_dir>/<src stem>.<jpg|png>`, returning that path.
///
/// See [`crop_to_file_as`] for the format rules.
///
/// # Errors
/// See [`CropError`].
pub fn crop_to_file(src: &Path, rect: Rect, dest_dir: &Path) -> Result<PathBuf, CropError> {
    crop_to_file_as(src, rect, dest_dir, &source_stem(src))
}

/// Crops `src` and writes `<dest_dir>/<stem>.<jpg|png>`, returning that path.
///
/// The format follows `src`'s extension: JPEG sources (`jpg`/`jpeg`, any case)
/// stay JPEG at quality 95; everything else becomes PNG. An empty `stem` falls
/// back to `src`'s own stem. On failure nothing this call created is left behind.
///
/// # Errors
/// See [`CropError`].
pub fn crop_to_file_as(
    src: &Path,
    rect: Rect,
    dest_dir: &Path,
    stem: &str,
) -> Result<PathBuf, CropError> {
    let cropped = crop_pixbuf(&load_oriented(src)?, rect)?;
    let is_jpeg = src
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"));
    let (ext, kind, options): (&str, &str, &[(&str, &str)]) = if is_jpeg {
        ("jpg", "jpeg", &[("quality", "95")])
    } else {
        ("png", "png", &[])
    };
    let stem = if stem.is_empty() {
        source_stem(src)
    } else {
        stem.to_owned()
    };
    let out = dest_dir.join(format!("{stem}.{ext}"));

    let created_dir = !dest_dir.exists();
    std::fs::create_dir_all(dest_dir).map_err(|source| CropError::Io {
        path: dest_dir.to_path_buf(),
        source,
    })?;
    if let Err(e) = cropped.savev(&out, kind, options) {
        let _ = std::fs::remove_file(&out);
        if created_dir {
            let _ = std::fs::remove_dir(dest_dir);
        }
        return Err(CropError::Save(e.to_string()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CORNERS: [Corner; 4] = [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomLeft,
        Corner::BottomRight,
    ];

    fn inside(r: Rect, img: (i32, i32)) -> bool {
        r.w >= 1 && r.h >= 1 && r.x >= 0 && r.y >= 0 && r.x + r.w <= img.0 && r.y + r.h <= img.1
    }

    fn ratio_error(r: Rect, ratio: Ratio) -> i64 {
        (i64::from(r.w) * i64::from(ratio.1) - i64::from(r.h) * i64::from(ratio.0)).abs()
    }

    fn ratio_ok(r: Rect, ratio: Ratio) -> bool {
        ratio_error(r, ratio) <= i64::from(ratio.0.max(ratio.1))
    }

    /// The point that `resized(corner, ..)` must keep fixed.
    fn anchor(r: Rect, corner: Corner) -> (i32, i32) {
        match corner {
            Corner::TopLeft => (r.x + r.w, r.y + r.h),
            Corner::TopRight => (r.x, r.y + r.h),
            Corner::BottomLeft => (r.x + r.w, r.y),
            Corner::BottomRight => (r.x, r.y),
        }
    }

    fn short(r: Rect) -> i32 {
        r.w.min(r.h)
    }

    fn two_colour(dir: &Path, name: &str, kind: &str, w: i32, h: i32) -> PathBuf {
        let pixbuf = Pixbuf::new(gdk_pixbuf::Colorspace::Rgb, false, 8, w, h).expect("pixbuf");
        pixbuf.fill(0xff00_00ff);
        pixbuf
            .new_subpixbuf(w / 2, 0, w - w / 2, h)
            .fill(0x0000_ffff);
        let path = dir.join(name);
        pixbuf.savev(&path, kind, &[]).expect("save");
        path
    }

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    #[test]
    fn crop_pixbuf_size_and_pixels() {
        let dir = tempfile::tempdir().unwrap();
        let path = two_colour(dir.path(), "a.png", "png", 20, 10);
        let src = load_oriented(&path).unwrap();
        let out = crop_pixbuf(&src, rect(10, 0, 10, 10)).unwrap();
        assert_eq!((out.width(), out.height()), (10, 10));
        let bytes = out.read_pixel_bytes();
        assert_eq!(&bytes[..3], &[0, 0, 255]);
        let left = crop_pixbuf(&src, rect(0, 0, 10, 10)).unwrap();
        assert_eq!(&left.read_pixel_bytes()[..3], &[255, 0, 0]);
    }

    #[test]
    fn crop_pixbuf_out_of_bounds_errors() {
        let dir = tempfile::tempdir().unwrap();
        let src = load_oriented(&two_colour(dir.path(), "a.png", "png", 20, 10)).unwrap();
        for r in [
            rect(11, 0, 10, 10),
            rect(0, 1, 10, 10),
            rect(-1, 0, 5, 5),
            rect(0, -1, 5, 5),
            rect(0, 0, 0, 5),
            rect(0, 0, 5, 0),
            rect(0, 0, 21, 10),
            rect(i32::MAX, 0, i32::MAX, 1),
        ] {
            assert!(
                matches!(crop_pixbuf(&src, r), Err(CropError::OutOfBounds)),
                "{r:?}"
            );
        }
    }

    #[test]
    fn crop_to_file_jpeg_stays_jpeg_with_exact_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = two_colour(dir.path(), "Photo.JPEG", "jpeg", 64, 36);
        let dest = dir.path().join("out");
        let out = crop_to_file(&path, rect(8, 4, 32, 18), &dest).unwrap();
        assert_eq!(out, dest.join("Photo.jpg"));
        let (format, w, h) = Pixbuf::file_info(&out).unwrap();
        assert_eq!(format.name().as_deref(), Some("jpeg"));
        assert_eq!((w, h), (32, 18));
    }

    #[test]
    fn crop_to_file_png_for_other_formats() {
        let dir = tempfile::tempdir().unwrap();
        let path = two_colour(dir.path(), "pic.bmp", "bmp", 40, 20);
        let dest = dir.path().join("out");
        let out = crop_to_file(&path, rect(0, 0, 20, 10), &dest).unwrap();
        assert_eq!(out, dest.join("pic.png"));
        let (format, w, h) = Pixbuf::file_info(&out).unwrap();
        assert_eq!(format.name().as_deref(), Some("png"));
        assert_eq!((w, h), (20, 10));
    }

    #[test]
    fn crop_to_file_leaves_source_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = two_colour(dir.path(), "a.png", "png", 20, 10);
        let before = std::fs::read(&path).unwrap();
        crop_to_file(&path, rect(0, 0, 10, 10), &dir.path().join("out")).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn crop_to_file_missing_source_errors_without_files() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("out");
        let err = crop_to_file(&dir.path().join("nope.jpg"), rect(0, 0, 1, 1), &dest);
        assert!(matches!(err, Err(CropError::Unreadable { .. })));
        assert!(!dest.exists());

        // Out of bounds into an existing folder leaves it empty.
        let path = two_colour(dir.path(), "a.png", "png", 20, 10);
        std::fs::create_dir(&dest).unwrap();
        let err = crop_to_file(&path, rect(0, 0, 50, 10), &dest);
        assert!(matches!(err, Err(CropError::OutOfBounds)));
        assert_eq!(std::fs::read_dir(&dest).unwrap().count(), 0);
    }

    #[test]
    fn crop_to_file_save_failure_leaves_no_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = two_colour(dir.path(), "a.png", "png", 20, 10);
        let dest = dir.path().join("out");
        std::fs::create_dir(&dest).unwrap();
        // A folder where the output file should go makes the save fail.
        std::fs::create_dir(dest.join("a.png")).unwrap();
        let err = crop_to_file(&path, rect(0, 0, 10, 10), &dest);
        assert!(matches!(err, Err(CropError::Save(_))));
        assert_eq!(std::fs::read_dir(&dest).unwrap().count(), 1);
    }

    #[test]
    fn add_with_cropped_file_records_original_name() {
        let dir = tempfile::tempdir().unwrap();
        let path = two_colour(dir.path(), "sunset.bmp", "bmp", 40, 20);
        let tmp = dir.path().join("crop");
        let cropped = crop_to_file(&path, rect(0, 0, 20, 10), &tmp).unwrap();
        let lib = crate::core::library::Library::open(dir.path().join("lib")).unwrap();
        let pair = lib.add("Sunset", &cropped, &cropped).unwrap();
        assert_eq!(pair.manifest.light.original_name, "sunset.png");
        assert_eq!(pair.manifest.dark.original_name, "sunset.png");
    }

    #[test]
    fn crop_to_file_as_uses_the_given_stem() {
        let dir = tempfile::tempdir().unwrap();
        let path = two_colour(dir.path(), "a.jpg", "jpeg", 64, 36);
        let dest = dir.path().join("out");
        let out = crop_to_file_as(&path, rect(0, 0, 32, 18), &dest, "holiday").unwrap();
        assert_eq!(out, dest.join("holiday.jpg"));
        let (format, w, h) = Pixbuf::file_info(&out).unwrap();
        assert_eq!(format.name().as_deref(), Some("jpeg"));
        assert_eq!((w, h), (32, 18));
    }

    #[test]
    fn crop_to_file_uses_source_stem() {
        let dir = tempfile::tempdir().unwrap();
        let path = two_colour(dir.path(), "a.jpg", "jpeg", 64, 36);
        let dest = dir.path().join("out");
        let out = crop_to_file(&path, rect(0, 0, 32, 18), &dest).unwrap();
        assert_eq!(out, dest.join("a.jpg"));
        // An empty stem also falls back to the source's own stem.
        let out = crop_to_file_as(&path, rect(0, 0, 32, 18), &dest, "").unwrap();
        assert_eq!(out, dest.join("a.jpg"));
    }

    #[test]
    fn replace_with_cropped_file_keeps_original_name_and_other_variant() {
        let dir = tempfile::tempdir().unwrap();
        let light_src = two_colour(dir.path(), "holiday.jpg", "jpeg", 64, 36);
        let dark_src = two_colour(dir.path(), "night.png", "png", 40, 20);
        let lib = crate::core::library::Library::open(dir.path().join("lib")).unwrap();
        let pair = lib.add("Holiday", &light_src, &dark_src).unwrap();
        let before_dark = pair.manifest.dark.clone();
        let old_light = pair.dir.join(&pair.manifest.light.file);
        assert!(old_light.is_file());

        // Crop the stored light file, naming the output after its original name.
        let stem = Path::new(&pair.manifest.light.original_name)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let tmp = dir.path().join("crop");
        let cropped = crop_to_file_as(&old_light, rect(0, 0, 32, 18), &tmp, &stem).unwrap();
        assert_eq!(cropped.file_name().unwrap(), "holiday.jpg");

        let after = lib
            .replace_image(pair.id(), crate::core::library::Variant::Light, &cropped)
            .unwrap();
        assert_eq!(after.manifest.light.file, "light-1.jpg");
        assert_eq!(after.manifest.light.original_name, "holiday.jpg");
        assert!(after.dir.join("light-1.jpg").is_file());
        assert!(!old_light.exists());
        assert_eq!(after.manifest.dark, before_dark);
        assert!(after.dir.join(&before_dark.file).is_file());
        let (_, w, h) = Pixbuf::file_info(after.dir.join("light-1.jpg")).unwrap();
        assert_eq!((w, h), (32, 18));

        let leftovers: Vec<_> = std::fs::read_dir(&after.dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with(".tmp-"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn replace_with_cropped_file_leaves_no_tmp_files() {
        let dir = tempfile::tempdir().unwrap();
        let light_src = two_colour(dir.path(), "holiday.jpg", "jpeg", 64, 36);
        let dark_src = two_colour(dir.path(), "night.png", "png", 40, 20);
        let lib = crate::core::library::Library::open(dir.path().join("lib")).unwrap();
        let pair = lib.add("Holiday", &light_src, &dark_src).unwrap();
        let stored = pair.dir.join(&pair.manifest.dark.file);

        // The UI's flow: crop into a temp folder, replace, remove the folder.
        let tmp = dir.path().join("duality-crop-test");
        std::fs::create_dir(&tmp).unwrap();
        let cropped = crop_to_file_as(&stored, rect(0, 0, 20, 10), &tmp, "night").unwrap();
        let after = lib
            .replace_image(pair.id(), crate::core::library::Variant::Dark, &cropped)
            .unwrap();
        // The crop is the only thing in the temp folder, so removing it cleans all.
        let in_tmp: Vec<_> = std::fs::read_dir(&tmp).unwrap().collect();
        assert_eq!(in_tmp.len(), 1);
        std::fs::remove_dir_all(&tmp).unwrap();

        // The pair folder holds just the manifest and the two images.
        let mut names: Vec<_> = std::fs::read_dir(&after.dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        let mut expected = vec![
            "manifest.json".to_owned(),
            after.manifest.light.file.clone(),
            after.manifest.dark.file.clone(),
        ];
        expected.sort();
        assert_eq!(names, expected);
        // No staging folders are left beside the pairs.
        let hidden: Vec<_> = std::fs::read_dir(lib.pairs_dir())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with('.'))
            .collect();
        assert!(hidden.is_empty(), "{hidden:?}");
    }

    #[test]
    fn fit_rect_wide_image_limits_height() {
        let r = fit_rect((4000, 1000), (16, 9));
        assert_eq!(
            r,
            Rect {
                x: 1111,
                y: 0,
                w: 1778,
                h: 1000
            }
        );
    }

    #[test]
    fn fit_rect_tall_image_limits_width() {
        let r = fit_rect((1000, 3000), (16, 9));
        assert_eq!(
            r,
            Rect {
                x: 0,
                y: 1218,
                w: 1000,
                h: 563
            }
        );
    }

    #[test]
    fn fit_rect_exact_ratio_is_full_image() {
        for img in [(1920, 1080), (3840, 2160), (16, 9)] {
            let r = fit_rect(img, (16, 9));
            assert_eq!(
                r,
                Rect {
                    x: 0,
                    y: 0,
                    w: img.0,
                    h: img.1
                }
            );
        }
        let r = fit_rect((1080, 1920), (9, 16));
        assert_eq!((r.w, r.h), (1080, 1920));
    }

    #[test]
    fn fit_rect_never_zero() {
        let r = fit_rect((1, 5000), (16, 9));
        assert_eq!((r.w, r.h), (1, 1));
        assert!(inside(r, (1, 5000)));
        let r = fit_rect((5000, 1), (9, 16));
        assert_eq!((r.w, r.h), (1, 1));
        assert!(inside(r, (5000, 1)));
    }

    #[test]
    fn fit_rect_zero_ratio_falls_back_to_default() {
        assert_eq!(
            fit_rect((4000, 1000), (0, 9)),
            fit_rect((4000, 1000), DEFAULT_RATIO)
        );
    }

    #[test]
    fn translated_clamps_to_image() {
        let img = (1000, 800);
        let r = Rect {
            x: 100,
            y: 100,
            w: 320,
            h: 180,
        };
        assert_eq!(r.translated(-500, 0, img).x, 0);
        assert_eq!(r.translated(5000, 0, img).x, 1000 - 320);
        assert_eq!(r.translated(0, -500, img).y, 0);
        assert_eq!(r.translated(0, 5000, img).y, 800 - 180);
        let moved = r.translated(10, -20, img);
        assert_eq!((moved.x, moved.y, moved.w, moved.h), (110, 80, 320, 180));
        let far = r.translated(i32::MAX, i32::MIN, img);
        assert_eq!((far.x, far.y), (680, 0));
    }

    #[test]
    fn translated_rect_larger_than_image_does_not_panic() {
        let r = Rect {
            x: 0,
            y: 0,
            w: 200,
            h: 200,
        };
        assert_eq!(r.translated(5, 5, (100, 100)), r);
    }

    #[test]
    fn resized_shrinks_along_one_axis() {
        let img = (1600, 900);
        let full = Rect {
            x: 0,
            y: 0,
            w: 1600,
            h: 900,
        };
        let r = full.resized(Corner::TopRight, -200, 0, DEFAULT_RATIO, img);
        assert_eq!(r.w, 1400);
        assert!(inside(r, img) && ratio_ok(r, DEFAULT_RATIO));
        assert_eq!((r.x, r.y + r.h), (0, 900));
        let r = full.resized(Corner::BottomRight, 0, -90, DEFAULT_RATIO, img);
        assert_eq!(r.h, 810);
    }

    #[test]
    fn resized_keeps_ratio_and_anchor() {
        let img = (4000, 3000);
        let ratio = (16, 9);
        let start = Rect {
            x: 1000,
            y: 1000,
            w: 1600,
            h: 900,
        };
        let offsets = [
            (0, 0),
            (100, 0),
            (-100, 0),
            (0, 100),
            (0, -100),
            (37, -11),
            (-250, 250),
            (300, 300),
            (-300, -300),
        ];
        for corner in CORNERS {
            for (dx, dy) in offsets {
                let r = start.resized(corner, dx, dy, ratio, img);
                assert!(inside(r, img), "{corner:?} {dx},{dy}: {r:?}");
                assert!(ratio_ok(r, ratio), "{corner:?} {dx},{dy}: {r:?}");
                assert_eq!(
                    anchor(r, corner),
                    anchor(start, corner),
                    "{corner:?} {dx},{dy}"
                );
            }
        }
        // Dragging the bottom-right corner outwards by 160 px grows the width by 160.
        let r = start.resized(Corner::BottomRight, 160, 0, ratio, img);
        assert_eq!(
            r,
            Rect {
                x: 1000,
                y: 1000,
                w: 1760,
                h: 990
            }
        );
        // The larger gesture wins: 90 px down beats 10 px right.
        let r = start.resized(Corner::BottomRight, 10, 90, ratio, img);
        assert_eq!((r.w, r.h), (1760, 990));
        // Dragging the top-left corner inwards shrinks towards the bottom-right.
        let r = start.resized(Corner::TopLeft, 160, 90, ratio, img);
        assert_eq!(
            r,
            Rect {
                x: 1160,
                y: 1090,
                w: 1440,
                h: 810
            }
        );
    }

    #[test]
    fn resized_clamps_to_image_edges() {
        let img = (4000, 3000);
        let ratio = (16, 9);
        let start = Rect {
            x: 1000,
            y: 1000,
            w: 1600,
            h: 900,
        };
        for corner in CORNERS {
            for (dx, dy) in [
                (100_000, 100_000),
                (-100_000, -100_000),
                (i32::MAX, i32::MIN),
            ] {
                let r = start.resized(corner, dx, dy, ratio, img);
                assert!(inside(r, img), "{corner:?} {dx},{dy}: {r:?}");
                assert!(ratio_ok(r, ratio), "{corner:?}: {r:?}");
                assert_eq!(anchor(r, corner), anchor(start, corner));
            }
        }
        // Growing to the bottom-right is limited by the right edge (room 3000 px).
        let r = start.resized(Corner::BottomRight, 100_000, 0, ratio, img);
        assert_eq!(
            r,
            Rect {
                x: 1000,
                y: 1000,
                w: 3000,
                h: 1688
            }
        );
        // Growing to the top-left is limited by the top edge (room 1900 px).
        let r = start.resized(Corner::TopLeft, -100_000, 0, ratio, img);
        assert_eq!((r.x + r.w, r.y + r.h), (2600, 1900));
        assert_eq!((r.w, r.h), (2600, 1463));
    }

    #[test]
    fn resized_respects_min_side() {
        let img = (4000, 3000);
        let start = Rect {
            x: 1000,
            y: 1000,
            w: 1600,
            h: 900,
        };
        for corner in CORNERS {
            // Drag well past the anchor, in both directions.
            let dx = if matches!(corner, Corner::TopLeft | Corner::BottomLeft) {
                5000
            } else {
                -5000
            };
            let dy = if matches!(corner, Corner::TopLeft | Corner::TopRight) {
                5000
            } else {
                -5000
            };
            let r = start.resized(corner, dx, dy, (16, 9), img);
            assert_eq!((r.w, r.h), (114, 64), "{corner:?}");
            assert_eq!(anchor(r, corner), anchor(start, corner));
        }
        // Portrait ratio: the short side is the width.
        let r = Rect {
            x: 1000,
            y: 0,
            w: 900,
            h: 1600,
        }
        .resized(Corner::BottomRight, -5000, -5000, (9, 16), img);
        assert_eq!((r.w, r.h), (64, 114));
    }

    #[test]
    fn resized_small_image_can_only_be_full_fit() {
        let img = (30, 20);
        let full = fit_rect(img, (16, 9));
        for corner in CORNERS {
            assert_eq!(full.resized(corner, 1000, 1000, (16, 9), img), full);
            assert_eq!(full.resized(corner, -1000, -1000, (16, 9), img), full);
        }
    }

    #[test]
    fn resized_inside_image_for_random_inputs() {
        let images = [
            (1, 1),
            (1, 5000),
            (5000, 1),
            (30, 20),
            (100, 4000),
            (640, 480),
            (1920, 1080),
            (1080, 1920),
            (4000, 3000),
            (16_384, 16_384),
            (16_384, 7),
        ];
        let ratios: [Ratio; 7] = [
            (16, 9),
            (9, 16),
            (16, 10),
            (4, 3),
            (1, 1),
            (21, 9),
            (3840, 2160),
        ];
        let deltas = [
            -100_000, -1234, -333, -64, -7, -1, 0, 1, 5, 63, 250, 1777, 100_000,
        ];
        for img in images {
            for ratio in ratios {
                let fit = fit_rect(img, ratio);
                assert!(inside(fit, img), "fit {img:?} {ratio:?}: {fit:?}");
                assert!(ratio_ok(fit, ratio), "fit {img:?} {ratio:?}: {fit:?}");
                let m = min_side(img);

                // Start from the full fit and from smaller boxes in several places.
                let mut starts = vec![fit];
                for shrink in [Corner::TopLeft, Corner::BottomRight] {
                    let inward = if shrink == Corner::TopLeft { 1 } else { -1 };
                    let small =
                        fit.resized(shrink, inward * fit.w / 2, inward * fit.h / 2, ratio, img);
                    starts.push(small);
                    starts.push(small.translated(i32::MIN, i32::MIN, img));
                    starts.push(small.translated(i32::MAX, i32::MAX, img));
                    starts.push(small.translated(i32::MAX, i32::MIN, img));
                }
                for start in starts {
                    assert!(inside(start, img), "start {img:?} {ratio:?}: {start:?}");
                    for corner in CORNERS {
                        for &dx in &deltas {
                            for &dy in &deltas {
                                let r = start.resized(corner, dx, dy, ratio, img);
                                let ctx = format!(
                                    "{img:?} {ratio:?} {start:?} {corner:?} {dx},{dy} -> {r:?}"
                                );
                                assert!(inside(r, img), "outside: {ctx}");
                                assert!(ratio_ok(r, ratio), "ratio: {ctx}");
                                assert_eq!(
                                    anchor(r, corner),
                                    anchor(start, corner),
                                    "anchor: {ctx}"
                                );
                                // The minimum holds unless the room at the anchor
                                // (at least the start box, give or take a pixel
                                // of rounding) is smaller.
                                assert!(short(r) >= m.min(short(start) - 1), "min side: {ctx}");
                                let t = r.translated(dx, dy, img);
                                assert!(inside(t, img), "translated outside: {ctx} -> {t:?}");
                                assert_eq!((t.w, t.h), (r.w, r.h));
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn min_side_small_image() {
        assert_eq!(min_side((30, 20)), 20);
        assert_eq!(min_side((20, 30)), 20);
        assert_eq!(min_side((4000, 3000)), 64);
        assert_eq!(min_side((64, 64)), 64);
    }
}
