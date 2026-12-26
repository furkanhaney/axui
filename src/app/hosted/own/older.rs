//! What an app kept while egui drew it, for the first time it runs without.
//! That file is a map of strings as eframe writes it: `{ "name": "value", }`.
use std::collections::BTreeMap;
use std::iter::Peekable;
use std::path::Path;
use std::str::Chars;

/// What egui keeps for itself there, which means nothing here.
const TOOLKIT: [&str; 2] = ["egui", "window"];

/// The values in the file beside `path`. None when there is none, or when any
/// of it cannot be read: half of what somebody kept would pass for all of it.
pub fn beside(path: &Path) -> Option<BTreeMap<String, String>> {
    let text = std::fs::read_to_string(path.with_file_name("app.ron")).ok()?;
    let mut values = map(&text)?;
    values.retain(|name, _| !TOOLKIT.contains(&name.as_str()));
    Some(values)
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

    /// Run by hand on a file somebody has: `AXUI_OLDER=<app.ron>`.
    #[test]
    #[ignore = "reads a file of the person's"]
    fn a_real_one_is_read() {
        let path = std::env::var("AXUI_OLDER").unwrap();
        let values = beside(Path::new(&path)).unwrap();
        println!("{} values, {:?}", values.len(), values.get("mosaic.open"));
    }
}
