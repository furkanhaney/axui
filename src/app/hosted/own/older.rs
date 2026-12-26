//! What an app kept while egui drew it, for the first time it runs without.
//! That file is a map of strings as eframe writes it: `{ "name": "value", }`.
use super::saved::Placed;
use std::collections::BTreeMap;
use std::iter::Peekable;
use std::path::Path;
use std::str::Chars;

/// What egui keeps for itself there. Only the window's size and zoom mean
/// anything here; see [`window`].
const TOOLKIT: [&str; 2] = ["egui", "window"];

/// The values in the file beside `path`. None when there is none, or when any
/// of it cannot be read: half of what somebody kept would pass for all of it.
pub fn beside(path: &Path) -> Option<BTreeMap<String, String>> {
    let text = std::fs::read_to_string(path.with_file_name("app.ron")).ok()?;
    let mut values = map(&text)?;
    values.retain(|name, _| !TOOLKIT.contains(&name.as_str()));
    Some(values)
}

/// How the window was left, from the same file.
pub fn window(path: &Path) -> Option<Placed> {
    let text = std::fs::read_to_string(path.with_file_name("app.ron")).ok()?;
    placed(&map(&text)?)
}
fn placed(values: &BTreeMap<String, String>) -> Option<Placed> {
    let toolkit = |name: &str| values.get(name).map_or("", String::as_str);
    let (window, egui) = (toolkit("window"), toolkit("egui"));
    // What follows a name, up to the end of its value.
    let after = |text: &str, name: &str| {
        let (_, rest) = text.split_once(name)?;
        let end = rest.find([',', ')'])?;
        Some(rest[..end].trim().to_owned())
    };
    let zoom = after(egui, "zoom_factor:").and_then(|zoom| zoom.parse().ok());
    let maximized = after(window, "maximized:").and_then(|on| on.parse().ok());
    if zoom.is_none() && maximized.is_none() {
        return None;
    }
    let size = window.split_once("inner_size_points:").and_then(|(_, at)| {
        let side = |name| after(at, name)?.parse().ok();
        Some([side("x:")?, side("y:")?])
    });
    let placed = Placed {
        size,
        maximized: maximized.unwrap_or(false),
        zoom: zoom.unwrap_or(1.0),
    };
    Placed::read(&placed.written())
}

fn map(text: &str) -> Option<BTreeMap<String, String>> {
    let mut text = text.chars().peekable();
    let mut values = BTreeMap::new();
    expect(&mut text, '{')?;
    loop {
        skip(&mut text);
        if text.next_if_eq(&'}').is_some() {
            skip(&mut text);
            return text.peek().is_none().then_some(values);
        }
        let name = string(&mut text)?;
        expect(&mut text, ':')?;
        values.insert(name, string(&mut text)?);
        skip(&mut text);
        if text.next_if_eq(&',').is_none() && text.peek() != Some(&'}') {
            return None;
        }
    }
}
fn skip(text: &mut Peekable<Chars<'_>>) {
    while text.next_if(|c| c.is_whitespace()).is_some() {}
}
fn expect(text: &mut Peekable<Chars<'_>>, c: char) -> Option<char> {
    skip(text);
    text.next_if_eq(&c)
}
fn string(text: &mut Peekable<Chars<'_>>) -> Option<String> {
    expect(text, '"')?;
    let mut words = String::new();
    loop {
        words.push(match text.next()? {
            '"' => return Some(words),
            '\\' => match text.next()? {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                '0' => '\0',
                same @ ('"' | '\'' | '\\') => same,
                'u' => {
                    text.next_if_eq(&'{')?;
                    let digits: String =
                        std::iter::from_fn(|| text.next_if(char::is_ascii_hexdigit)).collect();
                    text.next_if_eq(&'}')?;
                    char::from_u32(u32::from_str_radix(&digits, 16).ok()?)?
                }
                _ => return None,
            },
            c => c,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_is_read_as_it_was_or_not_at_all() {
        let strange = "a \"b\" \\ c\nd\te\r\0 it's \u{200d}\u{301} שלום 🙂";
        let escaped: String = strange.escape_debug().collect();
        let text = format!("{{\n    \"one\": \"{escaped}\",\n    \"mosaic.open\": \"x\\ny\",\n}}");
        let values = map(&text).unwrap();
        assert_eq!(values["one"], strange);
        assert_eq!(values["mosaic.open"], "x\ny");
        assert_eq!(map("{}"), Some(BTreeMap::new()));
        for end in 0..text.len() {
            // Cut short anywhere, it is nothing.
            assert_eq!(text.get(..end).and_then(map), None, "{end}");
        }
        for wrong in ["", "[]", "{\"a\": 1}", "{\"a\": \"\\q\"}", "{} x"] {
            assert_eq!(map(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn it_is_read_once_and_without_what_is_the_toolkits() {
        use super::super::saved::Kept;
        let dir = std::env::temp_dir().join(format!("axui-older-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let older = r#"{ "egui": "(zoom: 1)", "best": "7", }"#;
        std::fs::write(dir.join("app.ron"), older).unwrap();
        let path = dir.join("own.json");
        let mut kept = Kept::open(Some(path.clone()));
        assert_eq!(kept.values, BTreeMap::from([("best".into(), "7".into())]));
        kept.save(BTreeMap::from([("best".into(), "9".into())]))
            .unwrap();
        assert_eq!(Kept::open(Some(path)).values["best"], "9");
        // The one before is as it was, for whoever goes back.
        let left = std::fs::read_to_string(dir.join("app.ron")).unwrap();
        assert_eq!(left, older);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_window_is_as_egui_left_it() {
        let kept = |window: &str, egui: &str| {
            let named = |name: &str, value: &str| (name.to_owned(), value.to_owned());
            placed(&BTreeMap::from([
                named("window", window),
                named("egui", egui),
            ]))
        };
        let window = "(inner_position_pixels:None,fullscreen:false,maximized:true,\
                      inner_size_points:Some((x:1280.0,y:772.6667)))";
        let left = Placed {
            size: Some([1280.0, 772.6667]),
            maximized: true,
            zoom: 1.5,
        };
        assert_eq!(kept(window, "(options:(zoom_factor:1.5,a:1))"), Some(left));
        let zoomed = Placed {
            zoom: 1.2,
            ..Placed::new(false)
        };
        assert_eq!(kept("", "(zoom_factor:1.2)"), Some(zoomed));
        assert_eq!(kept("", "(zoom_factor:0.0)"), None);
        assert_eq!(kept("", ""), None);
    }

    /// Run by hand on a file somebody has: `AXUI_OLDER=<app.ron>`.
    #[test]
    #[ignore = "reads a file of the person's"]
    fn a_real_one_is_read() {
        let path = std::env::var("AXUI_OLDER").unwrap();
        let values = beside(Path::new(&path)).unwrap();
        println!("{} values, {:?}", values.len(), values.get("mosaic.open"));
        println!("{:?}", window(Path::new(&path)));
    }
}
