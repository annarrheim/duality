//! Drag and drop of one local image file onto a widget.

use std::fmt;
use std::path::PathBuf;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};

const DROP_CLASS: &str = "drop-target";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropError {
    NotLocal,
    TooMany,
    Empty,
}

impl fmt::Display for DropError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotLocal => "Only local files can be dropped",
            Self::TooMany => "Drop one image per slot",
            Self::Empty => "Nothing to drop",
        })
    }
}

impl std::error::Error for DropError {}

/// Extracts the single local file path from a dropped `gdk::FileList` or `gio::File`.
///
/// # Errors
/// See [`DropError`].
pub fn file_from_drop(value: &glib::Value) -> Result<PathBuf, DropError> {
    let file = if let Ok(list) = value.get::<gdk::FileList>() {
        let mut files = list.files();
        match files.len() {
            0 => return Err(DropError::Empty),
            1 => files.remove(0),
            _ => return Err(DropError::TooMany),
        }
    } else if let Ok(file) = value.get::<gio::File>() {
        file
    } else {
        return Err(DropError::Empty);
    };
    file.path().ok_or(DropError::NotLocal)
}

/// Makes `widget` accept a dropped file, highlighting it while a drag hovers.
pub fn attach(
    widget: &impl IsA<gtk::Widget>,
    on_drop: impl Fn(Result<PathBuf, DropError>) + 'static,
) {
    let target = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY);
    target.set_types(&[gdk::FileList::static_type(), gio::File::static_type()]);
    target.connect_enter(|target, _, _| {
        if let Some(widget) = target.widget() {
            widget.add_css_class(DROP_CLASS);
        }
        gdk::DragAction::COPY
    });
    target.connect_leave(|target| {
        if let Some(widget) = target.widget() {
            widget.remove_css_class(DROP_CLASS);
        }
    });
    target.connect_drop(move |target, value, _, _| {
        if let Some(widget) = target.widget() {
            widget.remove_css_class(DROP_CLASS);
        }
        on_drop(file_from_drop(value));
        true
    });
    widget.add_controller(target);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_file() {
        let value = gio::File::for_path("/tmp/a.png").to_value();
        assert_eq!(file_from_drop(&value), Ok(PathBuf::from("/tmp/a.png")));
        let list = gdk::FileList::from_array(&[gio::File::for_path("/tmp/b.png")]);
        assert_eq!(
            file_from_drop(&list.to_value()),
            Ok(PathBuf::from("/tmp/b.png"))
        );
    }

    #[test]
    fn two_files() {
        let list = gdk::FileList::from_array(&[
            gio::File::for_path("/tmp/a.png"),
            gio::File::for_path("/tmp/b.png"),
        ]);
        assert_eq!(file_from_drop(&list.to_value()), Err(DropError::TooMany));
    }

    #[test]
    fn empty_list() {
        // An empty list is a NULL boxed value, which GTK may deliver as such.
        let value = glib::Value::from_type(gdk::FileList::static_type());
        assert_eq!(file_from_drop(&value), Err(DropError::Empty));
    }

    #[test]
    fn non_local() {
        let value = gio::File::for_uri("https://example.com/a.png").to_value();
        assert_eq!(file_from_drop(&value), Err(DropError::NotLocal));
    }
}
