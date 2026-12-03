use axui::text::unicode::{graphemes, Document};

#[test]
fn delete_and_navigation_treat_user_characters_as_units() {
    for cluster in ["e\u{301}", "👨‍👩‍👧‍👦", "🇹🇷", "👍🏽", "क्ष", "\r\n"]
    {
        assert_eq!(graphemes(cluster).count(), 1, "{cluster}");
        let mut doc = Document::new(format!("a{cluster}z"));
        doc.set_caret(1, false);
        doc.move_grapheme(true, false);
        assert_eq!(doc.caret(), 1 + cluster.len());
        doc.delete(false);
        assert_eq!(doc.text(), "az");
        assert!(doc.undo());
        assert_eq!(doc.text(), format!("a{cluster}z"));
        assert_eq!(doc.caret(), 1 + cluster.len());
        assert!(doc.selection().is_empty());
        doc.set_caret(1, false);
        doc.delete(true);
        assert_eq!(doc.text(), "az");
        assert!(doc.undo());
        assert!(doc.redo());
        assert_eq!(doc.text(), "az");
    }
}
#[test]
fn source_and_clipboard_are_exact_logical_bytes() {
    let source = "e\u{301}\r\nעברית العربية\u{2066}abc\u{2069}\n";
    let mut doc = Document::new(source);
    doc.select_all();
    assert_eq!(doc.selected_text().as_bytes(), source.as_bytes());
    doc.insert("replacement");
    doc.undo();
    assert_eq!(doc.text().as_bytes(), source.as_bytes());
}
#[test]
fn preedit_never_becomes_saved_text_and_commits_once() {
    let mut doc = Document::new("old");
    doc.select_all();
    doc.set_preedit("に");
    doc.set_preedit("日本");
    assert_eq!(doc.text(), "old");
    assert_eq!(doc.display_text(), "日本");
    doc.cancel_preedit();
    assert_eq!(doc.display_text(), "old");
    doc.set_preedit("日本");
    doc.commit_preedit("日本語");
    assert_eq!(doc.text(), "日本語");
    doc.undo();
    assert_eq!(doc.text(), "old");
    assert!(!doc.undo(), "preedit updates must not enter undo history");
}
#[test]
fn hostile_hit_offsets_cannot_split_utf8_or_clusters() {
    let text = "a👩🏽‍💻e\u{301}z";
    for byte in 0..text.len() + 5 {
        let mut doc = Document::new(text);
        doc.set_caret(byte, false);
        assert!(axui::text::unicode::is_boundary(doc.text(), doc.caret()));
        doc.insert("!");
        assert!(doc.text().contains("👩🏽‍💻"));
        assert!(doc.text().contains("e\u{301}"));
    }
}
#[test]
fn combining_insert_can_join_existing_following_text() {
    let mut doc = Document::new("\u{301}");
    doc.insert("e");
    assert_eq!(doc.text(), "e\u{301}");
    assert_eq!(doc.caret(), doc.text().len());
    doc.delete(false);
    assert_eq!(doc.text(), "");
}

#[test]
fn unicode_word_deletion_restores_selection_and_caret_in_one_undo() {
    let text = "one e\u{301}cole   العربية";
    let mut doc = Document::new(text);
    doc.set_caret(text.len(), false);
    doc.delete_word(false);
    assert_eq!(doc.text(), "one e\u{301}cole   ");
    doc.undo();
    assert_eq!(doc.text(), text);
    assert_eq!(doc.caret(), text.len());
    assert!(doc.selection().is_empty());
    doc.set_caret(4, false);
    doc.delete_word(true);
    assert_eq!(doc.text(), "one    العربية");
    doc.undo();
    assert_eq!(doc.caret(), 4);
    doc.set_caret(0, false);
    doc.set_caret(3, true);
    doc.delete_word(false);
    assert_eq!(doc.text(), " e\u{301}cole   العربية");
    doc.undo();
    assert_eq!(doc.selection(), 0..3);
}

#[test]
fn source_unindent_preserves_clusters_and_is_one_undo_step() {
    for separator in ["\n", "\r\n", "\u{2028}"] {
        for indent in ["\t", "    "] {
            let original = format!("first{separator}{indent}e\u{301}👩🏽‍💻");
            let mut doc = Document::new(&original);
            doc.set_caret(original.len(), false);
            doc.unindent();
            assert_eq!(doc.text(), format!("first{separator}e\u{301}👩🏽‍💻"));
            assert_eq!(doc.caret(), doc.text().len());
            assert!(doc.undo());
            assert_eq!(doc.text(), original);
            assert_eq!(doc.caret(), original.len());
        }
    }
    let mut doc = Document::new("    selected");
    doc.set_caret(4, false);
    doc.set_caret(doc.text().len(), true);
    doc.unindent();
    assert_eq!(doc.text(), "");
    assert!(doc.undo());
    assert_eq!(doc.text(), "    selected");
    assert_eq!(doc.selection(), 4..12);
    for text in ["   short", "    \u{301}joined"] {
        let mut doc = Document::new(text);
        doc.set_caret(text.len(), false);
        doc.unindent();
        assert_eq!(doc.text(), text);
        assert!(!doc.undo());
    }
}
