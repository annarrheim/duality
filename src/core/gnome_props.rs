//! Rendering of GNOME Settings background-properties XML files.

use std::path::Path;

/// Every file Duality writes into the background-properties folder starts with this.
pub const PREFIX: &str = "duality-";

/// File name of the XML for the pair `id`: `duality-<id>.xml`.
#[must_use]
pub fn file_name(id: &str) -> String {
    format!("{PREFIX}{id}.xml")
}

/// Escapes the five XML special characters and drops characters XML 1.0 forbids.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t'
            | '\n'
            | '\r'
            | '\u{20}'..='\u{D7FF}'
            | '\u{E000}'..='\u{FFFD}'
            | '\u{10000}'..='\u{10FFFF}' => out.push(c),
            _ => {} // not allowed in XML 1.0
        }
    }
    out
}

/// The XML for one pair. The name and both paths are escaped.
#[must_use]
pub fn render(name: &str, light: &Path, dark: &Path) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE wallpapers SYSTEM \"gnome-wp-list.dtd\">\n\
<wallpapers>\n  \
<wallpaper deleted=\"false\">\n    \
<name>{}</name>\n    \
<filename>{}</filename>\n    \
<filename-dark>{}</filename-dark>\n    \
<options>zoom</options>\n    \
<shade_type>solid</shade_type>\n    \
<pcolor>#000000</pcolor>\n    \
<scolor>#000000</scolor>\n  \
</wallpaper>\n\
</wallpapers>\n",
        escape(name),
        escape(&light.to_string_lossy()),
        escape(&dark.to_string_lossy()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_drops_forbidden_xml_chars() {
        let xml = render("a\u{1}b\u{FFFE}c", Path::new("/l"), Path::new("/d"));
        assert!(xml.contains("<name>abc</name>"));
    }

    #[test]
    fn file_name_has_prefix_and_extension() {
        assert_eq!(file_name("alpine-3f9c2a"), "duality-alpine-3f9c2a.xml");
    }

    #[test]
    fn render_snapshot() {
        let xml = render(
            "Alpine",
            Path::new("/home/u/.local/share/duality/pairs/alpine-3f9c2a/light.jpg"),
            Path::new("/home/u/.local/share/duality/pairs/alpine-3f9c2a/dark.jpg"),
        );
        let expected = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE wallpapers SYSTEM "gnome-wp-list.dtd">
<wallpapers>
  <wallpaper deleted="false">
    <name>Alpine</name>
    <filename>/home/u/.local/share/duality/pairs/alpine-3f9c2a/light.jpg</filename>
    <filename-dark>/home/u/.local/share/duality/pairs/alpine-3f9c2a/dark.jpg</filename-dark>
    <options>zoom</options>
    <shade_type>solid</shade_type>
    <pcolor>#000000</pcolor>
    <scolor>#000000</scolor>
  </wallpaper>
</wallpapers>
"#;
        assert_eq!(xml, expected);
    }

    #[test]
    fn render_escapes_name_and_paths() {
        let xml = render(
            "Rock & Roll <3 \"q\" 'a'",
            Path::new("/a&b/l.jpg"),
            Path::new("/c<d>/d.jpg"),
        );
        assert!(xml.contains("<name>Rock &amp; Roll &lt;3 &quot;q&quot; &apos;a&apos;</name>"));
        assert!(xml.contains("<filename>/a&amp;b/l.jpg</filename>"));
        assert!(xml.contains("<filename-dark>/c&lt;d&gt;/d.jpg</filename-dark>"));
    }
}
