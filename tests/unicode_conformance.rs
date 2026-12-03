use axui::text::unicode::{graphemes, normalize, word_segments, BidiInfo, Level, Normalization::*};

fn rows(data: &str) -> impl Iterator<Item = (usize, &str)> {
    data.lines().enumerate().filter_map(|(n, line)| {
        let line = line.split('#').next().unwrap().trim();
        (!line.is_empty()).then_some((n + 1, line))
    })
}
fn decode(codes: &str) -> String {
    codes
        .split_whitespace()
        .map(|c| char::from_u32(u32::from_str_radix(c, 16).unwrap()).unwrap())
        .collect()
}

#[test]
fn table_versions_match_the_profile() {
    assert_eq!(
        unicode_normalization::UNICODE_VERSION,
        axui::text::unicode::VERSION
    );
    let (major, minor, patch) = axui::text::unicode::SEGMENTATION_VERSION;
    assert_eq!(
        unicode_segmentation::UNICODE_VERSION,
        (major.into(), minor.into(), patch.into())
    );
    assert_eq!(unicode_bidi::UNICODE_VERSION, (16, 0, 0));
}

#[test]
fn normalization_official_all_forms() {
    let mut count = 0;
    for (line, row) in rows(include_str!("unicode/data/16.0.0/NormalizationTest.txt")) {
        if row.starts_with('@') {
            continue;
        }
        let c: Vec<_> = row.split(';').take(5).map(decode).collect();
        assert_eq!(c.len(), 5);
        for i in 0..5 {
            assert_eq!(
                normalize(&c[i], Nfc),
                c[if i < 3 { 1 } else { 3 }],
                "NFC line {line} column {i}"
            );
            assert_eq!(
                normalize(&c[i], Nfd),
                c[if i < 3 { 2 } else { 4 }],
                "NFD line {line} column {i}"
            );
            assert_eq!(normalize(&c[i], Nfkc), c[3], "NFKC line {line} column {i}");
            assert_eq!(normalize(&c[i], Nfkd), c[4], "NFKD line {line} column {i}");
        }
        count += 1;
    }
    assert_eq!(count, 19965, "complete versioned corpus must execute");
}

fn segmentation(data: &str, words: bool) -> usize {
    let mut count = 0;
    for (line, row) in rows(data) {
        let mut text = String::new();
        let mut expected = Vec::new();
        for token in row.split_whitespace() {
            match token {
                "÷" => expected.push(text.len()),
                "×" => (),
                _ => text.push_str(&decode(token)),
            }
        }
        let mut actual: Vec<_> = if words {
            word_segments(&text).map(|r| r.start).collect()
        } else {
            graphemes(&text).map(|r| r.start).collect()
        };
        actual.push(text.len());
        assert_eq!(actual, expected, "boundary line {line}: {text:?}");
        count += 1;
    }
    count
}
#[test]
fn grapheme_break_official() {
    assert_eq!(
        segmentation(
            include_str!("unicode/data/17.0.0/GraphemeBreakTest.txt"),
            false
        ),
        766
    );
}
#[test]
fn word_break_official() {
    assert_eq!(
        segmentation(include_str!("unicode/data/17.0.0/WordBreakTest.txt"), true),
        1944
    );
}

fn check_bidi(
    text: &str,
    direction: Option<Level>,
    expected_level: Option<u8>,
    levels: &str,
    order: &str,
    line: usize,
) {
    let bidi = BidiInfo::new(text, direction);
    assert_eq!(bidi.paragraphs.len(), 1, "paragraph count line {line}");
    let para = &bidi.paragraphs[0];
    if let Some(expected) = expected_level {
        assert_eq!(para.level.number(), expected, "paragraph level line {line}");
    }
    let actual = bidi.reordered_levels_per_char(para, para.range.clone());
    let expected: Vec<_> = levels
        .split_whitespace()
        .map(|s| s.parse::<u8>().ok())
        .collect();
    assert_eq!(actual.len(), expected.len());
    for (i, (a, e)) in actual.iter().zip(&expected).enumerate() {
        if let Some(e) = e {
            assert_eq!(
                a.number(),
                *e,
                "bidi level line {line}, char {i}, base {direction:?}"
            );
        }
    }
    // X9 removes explicit formatting controls before L2; their levels are unspecified.
    let kept: Vec<_> = expected
        .iter()
        .enumerate()
        .filter_map(|(i, e)| e.map(|_| i))
        .collect();
    let kept_levels: Vec<_> = kept.iter().map(|&i| actual[i]).collect();
    let actual_order: Vec<_> = BidiInfo::reorder_visual(&kept_levels)
        .into_iter()
        .map(|i| kept[i])
        .collect();
    let expected_order: Vec<usize> = order
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    assert_eq!(
        actual_order, expected_order,
        "bidi reorder line {line}, base {direction:?}"
    );
}
#[test]
fn bidi_character_official() {
    let mut count = 0;
    for (line, row) in rows(include_str!("unicode/data/16.0.0/BidiCharacterTest.txt")) {
        let c: Vec<_> = row.split(';').collect();
        let direction = match c[1] {
            "0" => Some(Level::ltr()),
            "1" => Some(Level::rtl()),
            "2" => None,
            _ => panic!("direction"),
        };
        check_bidi(
            &decode(c[0]),
            direction,
            Some(c[2].parse().unwrap()),
            c[3],
            c[4],
            line,
        );
        count += 1;
    }
    assert_eq!(count, 91707);
}
#[test]
fn bidi_class_official() {
    let mut levels = "";
    let mut order = "";
    let mut count = 0;
    for (line, row) in rows(include_str!("unicode/data/16.0.0/BidiTest.txt")) {
        if let Some(s) = row.strip_prefix("@Levels:") {
            levels = s;
            continue;
        }
        if let Some(s) = row.strip_prefix("@Reorder:") {
            order = s;
            continue;
        }
        let (classes, flags) = row.split_once(';').unwrap();
        // Representatives have exactly these Bidi_Class values and no bracket pairing.
        let text: String = classes
            .split_whitespace()
            .map(|c| match c {
                "L" => 'a',
                "R" => 'א',
                "AL" => 'ا',
                "EN" => '0',
                "ES" => '+',
                "ET" => '$',
                "AN" => '٠',
                "CS" => ',',
                "NSM" => '\u{0300}',
                "BN" => '\u{00ad}',
                "B" => '\u{2029}',
                "S" => '\t',
                "WS" => ' ',
                "ON" => '!',
                "LRE" => '\u{202a}',
                "LRO" => '\u{202d}',
                "RLE" => '\u{202b}',
                "RLO" => '\u{202e}',
                "PDF" => '\u{202c}',
                "LRI" => '\u{2066}',
                "RLI" => '\u{2067}',
                "FSI" => '\u{2068}',
                "PDI" => '\u{2069}',
                _ => panic!("unknown class {c}"),
            })
            .collect();
        let flags = u8::from_str_radix(flags.trim(), 16).unwrap();
        for (flag, direction) in [(1, None), (2, Some(Level::ltr())), (4, Some(Level::rtl()))] {
            if flags & flag != 0 {
                check_bidi(&text, direction, None, levels, order, line);
                count += 1;
            }
        }
    }
    assert_eq!(count, 770241);
}

#[test]
fn normalization_unlisted_scalars_are_identity() {
    let mut listed = std::collections::HashSet::new();
    let mut part_one = false;
    for (_, row) in rows(include_str!("unicode/data/16.0.0/NormalizationTest.txt")) {
        if row.starts_with('@') {
            part_one = row.starts_with("@Part1");
            continue;
        }
        if part_one {
            listed.insert(decode(row.split(';').next().unwrap()));
        }
    }
    assert!(!listed.is_empty());
    for scalar in (0..=0x10ffff).filter_map(char::from_u32) {
        let text = scalar.to_string();
        if !listed.contains(&text) {
            for form in [Nfc, Nfd, Nfkc, Nfkd] {
                assert_eq!(normalize(&text, form), text, "unlisted {scalar:?} {form:?}");
            }
        }
    }
}

#[test]
fn line_break_official() {
    assert_eq!(axui::text::unicode::LINE_BREAK_VERSION, (17, 0, 0));
    let mut count = 0;
    for (line, row) in rows(include_str!("unicode/data/17.0.0/LineBreakTest.txt")) {
        let mut text = String::new();
        let mut expected = Vec::new();
        for token in row.split_whitespace() {
            match token {
                "÷" => expected.push(text.len()),
                "×" => (),
                _ => text.push_str(&decode(token)),
            }
        }
        let actual: Vec<_> = axui::text::unicode::linebreaks(&text)
            .map(|(byte, _)| byte)
            .collect();
        assert_eq!(actual, expected, "line break line {line}: {text:?}");
        count += 1;
    }
    assert_eq!(count, 19338, "complete versioned corpus must execute");
}

#[test]
fn mandatory_breaks_distinguish_newlines_from_soft_wraps() {
    use axui::text::unicode::{
        linebreaks,
        BreakOpportunity::{Allowed, Mandatory},
    };
    for separator in [
        "\n", "\r", "\r\n", "\u{b}", "\u{c}", "\u{85}", "\u{2028}", "\u{2029}",
    ] {
        let text = format!("a b{separator}c");
        assert_eq!(
            linebreaks(&text).collect::<Vec<_>>(),
            [
                (2, Allowed),
                (3 + separator.len(), Mandatory),
                (text.len(), Mandatory)
            ]
        );
    }
    assert_eq!(
        linebreaks("a\n\rb").collect::<Vec<_>>(),
        [(2, Mandatory), (3, Mandatory), (4, Mandatory)]
    );
}
