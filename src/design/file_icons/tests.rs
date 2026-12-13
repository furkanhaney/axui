use std::path::Path;

use super::*;

#[test]
fn well_known_names_win_over_their_extension() {
    assert_eq!(
        FileIcon::for_file("Cargo.toml").mark,
        FileMark::Icon(Icon::Cube)
    );
    assert_eq!(
        FileIcon::for_file("other.toml").mark,
        FileMark::Icon(Icon::Gear)
    );
    assert_eq!(
        FileIcon::for_file("README.md").mark,
        FileMark::Icon(Icon::TextDoc)
    );
    assert_eq!(
        FileIcon::for_file("AGENTS.md").mark,
        FileMark::Icon(Icon::Chip)
    );
    assert_eq!(
        FileIcon::for_file("Cargo.lock").mark,
        FileMark::Icon(Icon::Lock)
    );
}

#[test]
fn extensions_ignore_case_and_languages_get_badges() {
    assert_eq!(FileIcon::for_file("main.rs").mark, FileMark::Badge("RS"));
    assert_eq!(FileIcon::for_file("MAIN.RS").mark, FileMark::Badge("RS"));
    assert_eq!(
        FileIcon::for_file("tests.AX").mark,
        FileMark::Icon(Icon::Axe)
    );
    assert_eq!(
        FileIcon::for_file("photo.JPG").mark,
        FileMark::Icon(Icon::Image)
    );
}

#[test]
fn unknown_and_dotted_names_fall_back_to_a_plain_page() {
    let plain = FileMark::Icon(Icon::File);
    assert_eq!(FileIcon::for_file("data.unknownext").mark, plain);
    assert_eq!(FileIcon::for_file("noextension").mark, plain);
    // A leading dot is a hidden file, not an extension.
    assert_eq!(FileIcon::for_file(".rs").mark, plain);
}

#[test]
fn folders_have_their_own_table_and_default_to_amber() {
    assert_eq!(
        FileIcon::for_folder("src").mark,
        FileMark::Icon(Icon::Modules)
    );
    assert_eq!(
        FileIcon::for_folder("Tests").mark,
        FileMark::Icon(Icon::Checklist)
    );
    let ordinary = FileIcon::for_folder("ordinary");
    assert_eq!(ordinary.mark, FileMark::Icon(Icon::Folder));
    assert_eq!(ordinary.tone, FileTone::Amber);
    // A folder named like a file is still a folder.
    assert_eq!(
        FileIcon::for_path(Path::new("/x/notes.md"), true).mark,
        FileMark::Icon(Icon::Folder)
    );
    assert_eq!(
        FileIcon::for_path(Path::new("/x/notes.md"), false).mark,
        FileMark::Icon(Icon::TextDoc)
    );
}

#[test]
fn every_tone_takes_a_distinct_palette_color() {
    let palette = crate::design::palette::palette(0);
    let tones = [
        FileTone::Accent,
        FileTone::Red,
        FileTone::Gold,
        FileTone::Green,
        FileTone::Amber,
        FileTone::Dim,
        FileTone::Faint,
    ];
    for (i, a) in tones.iter().enumerate() {
        for b in &tones[i + 1..] {
            assert_ne!(a.color(palette), b.color(palette), "{a:?} and {b:?}");
        }
    }
}
