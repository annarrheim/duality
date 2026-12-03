//! Image intake: validates that a file is usable as a wallpaper.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Largest accepted width or height, in pixels.
pub const MAX_SIDE: i32 = 16_384;
/// Largest accepted file size, in bytes.
pub const MAX_BYTES: u64 = 200_000_000;
/// Content types GNOME Shell can use as a wallpaper.
pub const ACCEPTED: &[&str] = &[
    "image/jpeg",
    "image/png",
    "image/webp",
    "image/heif",
    "image/heic",
    "image/jxl",
    "image/tiff",
    "image/bmp",
    "image/svg+xml",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageInfo {
    pub content_type: String,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{name} isn't an image")]
    NotAnImage { name: String },
    #[error("{format} images can't be used as wallpaper by GNOME Shell")]
    Unsupported { format: String },
    #[error("{name} is too large ({width}×{height}), the limit is 16384 px per side")]
    TooLarge {
        name: String,
        width: i32,
        height: i32,
    },
    #[error("{name} is larger than 200 MB")]
    FileTooBig { name: String },
    #[error("couldn't read {name}")]
    Unreadable { name: String },
}

/// Whether `content_type` is exactly one of [`ACCEPTED`].
#[must_use]
pub fn is_supported(content_type: &str) -> bool {
    ACCEPTED.contains(&content_type)
}

/// Upper-case format name of an `image/*` type, without `x-` prefix or `+suffix`.
fn format_name(content_type: &str) -> String {
    let sub = content_type.strip_prefix("image/").unwrap_or(content_type);
    let sub = sub.strip_prefix("x-").unwrap_or(sub);
    let sub = sub.split('+').next().unwrap_or(sub);
    sub.to_uppercase()
}

/// Validate `path` as a wallpaper image and return its type and dimensions.
///
/// # Errors
/// See [`ImageError`].
pub fn check(path: &Path) -> Result<ImageInfo, ImageError> {
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let io = |source| ImageError::Io {
        path: path.to_path_buf(),
        source,
    };

    let meta = fs::metadata(path).map_err(io)?;
    if meta.len() > MAX_BYTES {
        return Err(ImageError::FileTooBig { name });
    }

    // Sniff the type from the bytes only: gio trusts a known file extension.
    let mut head = Vec::with_capacity(4096);
    fs::File::open(path)
        .and_then(|file| file.take(4096).read_to_end(&mut head))
        .map_err(io)?;
    let (guessed, _uncertain) = gio::content_type_guess(None::<&str>, head.as_slice());
    let content_type = gio::content_type_get_mime_type(&guessed)
        .map_or_else(|| guessed.to_string(), |m| m.to_string());

    if !content_type.starts_with("image/") {
        return Err(ImageError::NotAnImage { name });
    }
    if !is_supported(&content_type) {
        return Err(ImageError::Unsupported {
            format: format_name(&content_type),
        });
    }

    let Some((_, width, height)) = gdk_pixbuf::Pixbuf::file_info(path) else {
        return Err(ImageError::Unreadable { name });
    };
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(ImageError::TooLarge {
            name,
            width,
            height,
        });
    }
    Ok(ImageInfo {
        content_type,
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_image(dir: &Path, name: &str, kind: &str, w: i32, h: i32) -> PathBuf {
        let pixbuf =
            gdk_pixbuf::Pixbuf::new(gdk_pixbuf::Colorspace::Rgb, false, 8, w, h).expect("pixbuf");
        pixbuf.fill(0x3366_99ff);
        let path = dir.join(name);
        pixbuf.savev(&path, kind, &[]).expect("save");
        path
    }

    #[test]
    fn accepts_jpeg_and_png_with_dimensions() {
        let dir = tempfile::tempdir().unwrap();
        for (name, kind, ct) in [
            ("a.jpg", "jpeg", "image/jpeg"),
            ("a.png", "png", "image/png"),
        ] {
            let path = write_image(dir.path(), name, kind, 64, 32);
            let info = check(&path).unwrap();
            assert_eq!(
                info,
                ImageInfo {
                    content_type: ct.into(),
                    width: 64,
                    height: 32
                }
            );
        }
    }

    #[test]
    fn rejects_avif_as_unsupported() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.avif");
        let mut bytes = vec![
            0x00, 0x00, 0x00, 0x1C, 0x66, 0x74, 0x79, 0x70, 0x61, 0x76, 0x69, 0x66, 0x00, 0x00,
            0x00, 0x00, 0x61, 0x76, 0x69, 0x66, 0x6D, 0x69, 0x66, 0x31, 0x6D, 0x69, 0x61, 0x66,
        ];
        bytes.extend([0u8; 64]);
        fs::write(&path, bytes).unwrap();
        match check(&path) {
            Err(ImageError::Unsupported { format }) => assert_eq!(format, "AVIF"),
            other => panic!("unexpected: {other:?}"),
        }
    }

    const AVIF_HEAD: [u8; 28] = [
        0x00, 0x00, 0x00, 0x1C, 0x66, 0x74, 0x79, 0x70, 0x61, 0x76, 0x69, 0x66, 0x00, 0x00, 0x00,
        0x00, 0x61, 0x76, 0x69, 0x66, 0x6D, 0x69, 0x66, 0x31, 0x6D, 0x69, 0x61, 0x66,
    ];

    #[test]
    fn content_type_ignores_extension() {
        let dir = tempfile::tempdir().unwrap();

        let avif = dir.path().join("a.png");
        let mut bytes = AVIF_HEAD.to_vec();
        bytes.extend([0u8; 64]);
        fs::write(&avif, bytes).unwrap();
        match check(&avif) {
            Err(ImageError::Unsupported { format }) => assert_eq!(format, "AVIF"),
            other => panic!("unexpected: {other:?}"),
        }

        let text = dir.path().join("t.jpg");
        fs::write(&text, "hello world\n").unwrap();
        assert!(matches!(
            check(&text),
            Err(ImageError::NotAnImage { name }) if name == "t.jpg"
        ));

        let png = write_image(dir.path(), "x.png", "png", 8, 8);
        let renamed = dir.path().join("x.jpg");
        fs::rename(&png, &renamed).unwrap();
        assert_eq!(check(&renamed).unwrap().content_type, "image/png");
    }

    #[test]
    fn rejects_text_as_not_an_image() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        fs::write(&path, "hello world\n").unwrap();
        assert!(matches!(
            check(&path),
            Err(ImageError::NotAnImage { name }) if name == "a.txt"
        ));
    }

    #[test]
    fn rejects_too_wide_png() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_image(dir.path(), "wide.png", "png", 16_385, 1);
        assert!(matches!(
            check(&path),
            Err(ImageError::TooLarge {
                width: 16_385,
                height: 1,
                ..
            })
        ));
    }

    #[test]
    fn missing_file_is_io_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            check(&dir.path().join("missing.png")),
            Err(ImageError::Io { .. })
        ));
    }

    #[test]
    fn is_supported_matches_exactly() {
        assert!(is_supported("image/svg+xml"));
        assert!(is_supported("image/jpeg"));
        assert!(!is_supported("image/avif"));
        assert!(!is_supported("image/jpeg2"));
        assert!(!is_supported("text/plain"));
    }

    #[test]
    fn format_name_derivation() {
        assert_eq!(format_name("image/avif"), "AVIF");
        assert_eq!(format_name("image/x-portable-anymap"), "PORTABLE-ANYMAP");
        assert_eq!(format_name("image/svg+xml"), "SVG");
    }
}
