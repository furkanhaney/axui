use super::*;

/// English is the source column, and the kit shipped these exact strings before the table
/// existed. Pinning them keeps the migration honest: an English build must be byte-identical
/// to the one every app is already wearing, or this stopped being a translation and became a
/// redesign nobody asked for.
#[test]
fn english_is_exactly_what_the_kit_painted_before() {
    set_lang(Lang::En);
    for (word, was) in [
        (Word::File, "File"),
        (Word::Quit, "Quit"),
        (Word::View, "View"),
        (Word::ZoomIn, "Zoom in"),
        (Word::ZoomOut, "Zoom out"),
        (Word::ActualSize, "Actual size"),
        (Word::Help, "Help"),
        (Word::About, "About"),
        (Word::Version, "Version"),
        (Word::Id, "Id"),
        (Word::Undo, "Undo"),
        (Word::Cut, "Cut"),
        (Word::Copy, "Copy"),
        (Word::Paste, "Paste"),
        (Word::Delete, "Delete"),
        (Word::SelectAll, "Select all"),
        (Word::Minimize, "Minimize"),
        (Word::Maximize, "Maximize"),
        (Word::Restore, "Restore"),
        (Word::Close, "Close"),
    ] {
        assert_eq!(word.text(), was, "{word:?} changed its English");
    }
}

/// Every word exists in every language. A missing column is the failure this table is here
/// to make impossible — the one that reached Studio's canvas menu, where four keys shipped
/// in English only and four catalogs quietly fell back for a month.
#[test]
fn every_word_is_written_in_every_language() {
    for lang in Lang::ALL {
        for word in Word::ALL {
            let text = word.in_lang(lang);
            assert!(!text.is_empty(), "{word:?} is empty in {}", lang.tag());
            assert_eq!(
                text.trim(),
                text,
                "{word:?} in {} has edge space",
                lang.tag()
            );
        }
    }
}

/// A column that is quietly English is worse than a missing one: it looks translated and is
/// not. Proper nouns and borrowings are exempt — Turkish and French both write "Version" as
/// a word of their own, and an id is an id — so the rule is stated as a budget on how much
/// of a column may coincide with English rather than as a ban.
#[test]
fn no_column_is_secretly_english() {
    for lang in Lang::ALL {
        if lang == Lang::En {
            continue;
        }
        let same = Word::ALL
            .iter()
            .filter(|word| word.in_lang(lang) == word.in_lang(Lang::En))
            .count();
        assert!(
            same <= 2,
            "{} repeats English for {same} of {} words — that column is not translated",
            lang.tag(),
            Word::ALL.len()
        );
    }
}

#[test]
fn a_tag_resolves_to_the_language_a_reader_meant() {
    for (tag, expected) in [
        ("tr", Some(Lang::Tr)),
        ("tr_TR.UTF-8", Some(Lang::Tr)),
        ("TR-tr", Some(Lang::Tr)),
        ("en", Some(Lang::En)),
        ("en_US.UTF-8", Some(Lang::En)),
        ("es-419", Some(Lang::Es)),
        ("fr_FR@euro", Some(Lang::Fr)),
        ("zh-Hans", Some(Lang::ZhHans)),
        ("zh-CN", Some(Lang::ZhHans)),
        ("zh-SG", Some(Lang::ZhHans)),
        // Traditional is a different set of words, and a bare `zh` has not said which.
        ("zh", None),
        ("zh-TW", None),
        ("zh-Hant", None),
        ("de", None),
        ("", None),
        ("not a tag", None),
    ] {
        assert_eq!(Lang::parse(tag), expected, "parsing {tag:?}");
    }
}

#[test]
fn the_current_language_is_what_was_last_set() {
    assert_eq!(lang(), Lang::En, "English until someone says otherwise");
    set_lang(Lang::Tr);
    assert_eq!(lang(), Lang::Tr);
    assert_eq!(word(Word::Close), "Kapat");
    assert_eq!(
        Word::Close.in_lang(Lang::Fr),
        "Fermer",
        "asking for one language does not change the process's"
    );
    set_lang(Lang::En);
    assert_eq!(word(Word::Close), "Close");
}

#[test]
fn every_language_survives_the_current_language_column_round_trip() {
    for expected in Lang::ALL {
        set_lang(expected);
        assert_eq!(
            lang(),
            expected,
            "{} column resolved incorrectly",
            expected.tag()
        );
    }
    set_lang(Lang::En);
}

// --- from_environment: which POSIX variable wins, and that it hands the RAW value to
// Lang::parse rather than reimplementing its own (weaker) matching ------------------------

/// [`Lang::from_environment`] reads `std::env::var` directly — the crate is
/// `unsafe_code = "deny"` and `std::env::set_var` has been unsafe since Rust 1.82, so no test
/// running IN this process can set a variable safely. A CHILD process's environment can be
/// set safely, so — following `prefs_tests.rs::config_dir_reads_each_variable_into_its_own_slot`
/// exactly — this test re-executes its own test binary under a controlled environment and
/// reads the answer back out of stdout.
///
/// Three traps that binding (`prefs_tests.rs`) documents and this test inherits: libtest
/// filters by the module path WITHOUT the crate segment, so the filter must be stripped or the
/// child runs zero tests and exits 0 looking green; libtest's own output surrounds the child's,
/// so the line must be marked and the parent must search for the marker; and the three
/// variables must be cleared before being set, or the machine running the suite changes the
/// answer.
const PROBE: &str = "KIT_TEXT_FROM_ENVIRONMENT_PROBE";

#[test]
fn from_environment_reads_lc_all_then_lc_messages_then_lang_and_hands_parse_the_raw_value() {
    // Child half: print what from_environment actually resolved, and stop before libtest
    // reports anything, so the parent reads exactly one line.
    if std::env::var_os(PROBE).is_some() {
        println!("{PROBE}={}", Lang::from_environment().tag());
        std::io::Write::flush(&mut std::io::stdout()).ok();
        std::process::exit(0);
    }

    let exe = std::env::current_exe().expect("a test binary knows its own path");
    let ask = |vars: &[(&str, &str)]| -> String {
        let mut cmd = std::process::Command::new(&exe);
        // The filter must be the test's FULL path, built from module_path! so a rename of
        // the module cannot silently turn this into a zero-test child that "passes".
        let module = module_path!()
            .split_once("::")
            .map_or(module_path!(), |(_crate, rest)| rest);
        cmd.arg(format!(
            "{module}::from_environment_reads_lc_all_then_lc_messages_then_lang_and_hands_parse_the_raw_value"
        ))
        .arg("--exact")
        .arg("--nocapture")
        .env(PROBE, "1")
        // Clear all three, then set only what this case is about, so the machine running
        // the suite cannot change the answer.
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove("LANG");
        for (key, value) in vars {
            cmd.env(key, value);
        }
        let out = cmd.output().expect("the probe child must run");
        let text = String::from_utf8_lossy(&out.stdout);
        // libtest writes its own lines around ours, so find the marked one.
        text.lines()
            .find_map(|line| line.trim().strip_prefix(&format!("{PROBE}=")))
            .unwrap_or_else(|| panic!("the child printed no probe line; stdout was {text:?}"))
            .to_string()
    };

    // Every case's expected tag comes from Lang::tag() on the variant Lang::parse would
    // itself produce — this test pins the ENVIRONMENT wiring (which variable, in what
    // order, and that the raw value reaches parse), never re-litigating parse's own
    // policy (already proven by `a_tag_resolves_to_the_language_a_reader_meant`).
    for (case, vars, expected) in [
        (
            "LC_ALL wins over LC_MESSAGES and LANG",
            vec![("LC_ALL", "tr"), ("LC_MESSAGES", "es"), ("LANG", "fr")],
            Lang::Tr.tag(),
        ),
        (
            "LC_MESSAGES wins over LANG when LC_ALL is absent",
            vec![("LC_MESSAGES", "fr"), ("LANG", "es")],
            Lang::Fr.tag(),
        ),
        (
            "LANG is reached when both others are absent",
            vec![("LANG", "es")],
            Lang::Es.tag(),
        ),
        (
            "a locale suffix on LANG is stripped, the same as a direct parse",
            vec![("LANG", "zh_CN.UTF-8")],
            Lang::ZhHans.tag(),
        ),
        ("nothing set falls back to English", vec![], Lang::En.tag()),
        (
            "an unrecognised value falls back to English, not to whatever was tried",
            vec![("LC_ALL", "de_DE.UTF-8")],
            Lang::En.tag(),
        ),
    ] {
        assert_eq!(ask(&vars), expected, "{case}");
    }
}

/// Every language names itself in its own script, and no two share a tag.
#[test]
fn a_picker_can_show_every_language_to_the_person_who_reads_it() {
    let mut tags: Vec<&str> = Lang::ALL.iter().map(|lang| lang.tag()).collect();
    tags.sort_unstable();
    tags.dedup();
    assert_eq!(tags.len(), Lang::ALL.len(), "two languages share a tag");
    let mut endonyms: Vec<&str> = Lang::ALL.iter().map(|lang| lang.endonym()).collect();
    endonyms.sort_unstable();
    endonyms.dedup();
    assert_eq!(
        endonyms.len(),
        Lang::ALL.len(),
        "two languages answer to one name"
    );
    for lang in Lang::ALL {
        assert_eq!(
            Lang::parse(lang.tag()),
            Some(lang),
            "{} does not round-trip",
            lang.tag()
        );
    }
}

#[test]
fn each_language_picks_its_own_words() {
    for l in Lang::ALL {
        let picked = l.pick(Lang::En, Lang::Tr, Lang::Es, Lang::Fr, Lang::ZhHans);
        assert_eq!(picked, l);
    }
}
