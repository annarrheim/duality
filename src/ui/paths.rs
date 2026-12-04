//! Where Duality keeps its data. Inside a snap `glib::user_data_dir()` is the
//! snap-private folder, so the real home is used instead (through the
//! `wallpaper-library` and `gnome-background-properties` plugs).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use gtk::glib;

/// The real `~/.local/share`, also inside a snap.
pub fn data_home() -> PathBuf {
    data_home_from(
        std::env::var_os("SNAP").as_deref(),
        std::env::var_os("SNAP_REAL_HOME").as_deref(),
        glib::user_data_dir(),
    )
}

/// `data_home()/duality`, the root passed to `Library::open`.
pub fn library_root() -> PathBuf {
    data_home().join("duality")
}

/// `data_home()/gnome-background-properties`.
pub fn gnome_properties_dir() -> PathBuf {
    data_home().join("gnome-background-properties")
}

/// `Some("duality")` inside a snap (`$SNAP_NAME`), else `None`.
pub fn snap_name() -> Option<String> {
    snap_name_from(
        std::env::var_os("SNAP").as_deref(),
        std::env::var_os("SNAP_NAME").as_deref(),
    )
}

fn snap_name_from(snap: Option<&OsStr>, name: Option<&OsStr>) -> Option<String> {
    snap?;
    let name = name.map(|n| n.to_string_lossy().into_owned());
    name.filter(|n| !n.is_empty())
        .or_else(|| Some("duality".to_owned()))
}

/// Pure, for tests: `snap` = `$SNAP`, `real_home` = `$SNAP_REAL_HOME`.
fn data_home_from(snap: Option<&OsStr>, real_home: Option<&OsStr>, fallback: PathBuf) -> PathBuf {
    if snap.is_none() {
        return fallback;
    }
    match real_home.map(Path::new) {
        Some(home) if !home.as_os_str().is_empty() && home.is_absolute() => {
            home.join(".local/share")
        }
        _ => {
            glib::g_warning!(
                "duality",
                "SNAP_REAL_HOME is not usable; data will be snap-private"
            );
            fallback
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fb() -> PathBuf {
        PathBuf::from("/fallback")
    }

    #[test]
    fn outside_snap_uses_fallback() {
        let home = OsStr::new("/home/a");
        assert_eq!(data_home_from(None, Some(home), fb()), fb());
        assert_eq!(data_home_from(None, None, fb()), fb());
    }

    #[test]
    fn snap_uses_real_home() {
        let snap = OsStr::new("/snap/duality/x1");
        let home = OsStr::new("/home/a");
        assert_eq!(
            data_home_from(Some(snap), Some(home), fb()),
            PathBuf::from("/home/a/.local/share")
        );
    }

    #[test]
    fn snap_without_real_home_falls_back() {
        let snap = OsStr::new("/snap/duality/x1");
        assert_eq!(data_home_from(Some(snap), None, fb()), fb());
        assert_eq!(data_home_from(Some(snap), Some(OsStr::new("")), fb()), fb());
        assert_eq!(
            data_home_from(Some(snap), Some(OsStr::new("rel/home")), fb()),
            fb()
        );
    }
}
