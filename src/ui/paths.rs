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

/// The snap's instance name inside a snap, else `None`. Prefers
/// `$SNAP_INSTANCE_NAME` (e.g. `duality_foo` for a parallel install), then
/// `$SNAP_NAME`, then `"duality"`.
pub fn snap_name() -> Option<String> {
    snap_name_from(
        std::env::var_os("SNAP").as_deref(),
        std::env::var_os("SNAP_INSTANCE_NAME").as_deref(),
        std::env::var_os("SNAP_NAME").as_deref(),
    )
}

fn snap_name_from(
    snap: Option<&OsStr>,
    instance: Option<&OsStr>,
    name: Option<&OsStr>,
) -> Option<String> {
    snap?;
    [instance, name]
        .into_iter()
        .flatten()
        .map(|n| n.to_string_lossy().into_owned())
        .find(|n| !n.is_empty())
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
    fn snap_name_precedence() {
        let snap = OsStr::new("/snap/duality/x1");
        let instance = OsStr::new("duality_foo");
        let name = OsStr::new("duality");
        assert_eq!(
            snap_name_from(Some(snap), Some(instance), Some(name)),
            Some("duality_foo".to_owned())
        );
        assert_eq!(
            snap_name_from(Some(snap), Some(OsStr::new("")), Some(name)),
            Some("duality".to_owned())
        );
        assert_eq!(
            snap_name_from(Some(snap), None, None),
            Some("duality".to_owned())
        );
        assert_eq!(snap_name_from(None, Some(instance), Some(name)), None);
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
