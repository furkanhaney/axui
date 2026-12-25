//! The dialog Axui draws, used as a person uses it.
use super::file_dialog::{Answer, FileDialog};
use crate::app::hosted::{Caret, Context, Document, Key, Shortcut};
use crate::testing::bench::{Bench, Page, Setup};
use std::path::Path;

#[derive(Default)]
struct Asking {
    dialog: Option<FileDialog>,
    answers: Vec<Answer>,
}

fn frame(state: &mut Asking, ctx: &Context<'_>) {
    ctx.body(false, |ui| ui.label("The page"));
    state
        .answers
        .extend(FileDialog::answer(&mut state.dialog, ctx));
}

fn ask(dialog: FileDialog) -> Bench<Page<Asking>> {
    let state = Asking {
        dialog: Some(dialog),
        answers: Vec::new(),
    };
    let mut bench = Setup::new().size(900.0, 700.0).page(state, frame);
    bench.settle();
    bench
}

/// A folder with two texts, a picture, a hidden file and a folder with a text.
fn folder() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("letters")).unwrap();
    for name in ["b.txt", "A.txt", "photo.PNG", ".hidden", "letters/home.txt"] {
        std::fs::write(dir.path().join(name), name).unwrap();
    }
    dir
}

fn answered(bench: &mut Bench<Page<Asking>>, path: &Path) {
    bench.settle();
    let state = &bench.app().state;
    assert_eq!(state.answers, [Answer::Chosen(path.to_path_buf())]);
    assert!(state.dialog.is_none());
}

#[test]
fn a_file_is_found_in_a_folder_and_opened() {
    let dir = folder();
    let mut bench = ask(FileDialog::open().starting_in(dir.path()));
    assert!(!bench.has(".hidden"));
    let top = |name: &str| bench.part(name).rect.y;
    assert!(top("letters") < top("A.txt") && top("A.txt") < top("b.txt"));
    bench.press("Open");
    assert!(
        bench.app().state.answers.is_empty(),
        "nothing is chosen yet"
    );
    bench.press("letters");
    bench.settle();
    assert!(!bench.has("b.txt"));
    bench.press("home.txt");
    bench.press("Open");
    answered(&mut bench, &dir.path().join("letters/home.txt"));
}

#[test]
fn it_goes_up_and_a_double_click_opens() {
    let dir = folder();
    let mut bench = ask(FileDialog::open().starting_in(dir.path().join("letters")));
    bench.press("Parent folder");
    bench.settle();
    let at = bench.part("b.txt").rect.center();
    bench.double_click(at);
    answered(&mut bench, &dir.path().join("b.txt"));
}

#[test]
fn only_the_files_asked_for_are_shown() {
    let dir = folder();
    let dialog = FileDialog::open().starting_in(dir.path());
    let bench = ask(dialog.only("Picture", &["png"]));
    assert!(bench.has("photo.PNG") && bench.has("letters") && !bench.has("b.txt"));
}

#[test]
fn a_folder_is_the_one_that_is_shown() {
    let dir = folder();
    let mut bench = ask(FileDialog::folder().starting_in(dir.path()));
    assert!(!bench.has("b.txt"));
    bench.press("letters");
    bench.settle();
    bench.press("Use this folder");
    answered(&mut bench, &dir.path().join("letters"));
}

#[test]
fn a_new_name_is_typed_at_once_and_enter_saves() {
    let dir = folder();
    let mut bench = ask(FileDialog::save("").starting_in(dir.path()));
    bench.type_text("new.txt");
    bench.key(Shortcut::Plain, Key::Enter);
    answered(&mut bench, &dir.path().join("new.txt"));
}

#[test]
fn a_name_that_is_taken_is_asked_about_each_time() {
    let dir = folder();
    let mut bench = ask(FileDialog::save_beside(&dir.path().join("b.txt")));
    bench.press("Save");
    bench.settle();
    assert!(bench.app().state.answers.is_empty() && bench.has("Replace"));
    // Another name is another question.
    bench.press("A.txt");
    bench.settle();
    bench.press("Save");
    bench.settle();
    assert!(bench.app().state.answers.is_empty());
    bench.press("Replace");
    answered(&mut bench, &dir.path().join("A.txt"));
}

#[test]
fn a_name_stays_in_the_folder_shown() {
    let dir = folder();
    for name in ["", "..", "../b.txt", "/b.txt", "letters/"] {
        let mut bench = ask(FileDialog::save(name).starting_in(dir.path()));
        bench.press("Save");
        bench.settle();
        assert!(bench.app().state.answers.is_empty(), "{name:?}");
    }
    // A folder's name leads into it.
    let mut bench = ask(FileDialog::save("letters").starting_in(dir.path()));
    bench.press("Save");
    bench.settle();
    assert!(bench.app().state.answers.is_empty() && bench.has("home.txt"));
}

#[test]
fn a_folder_that_is_not_there_yet_can_be_saved_to() {
    let dir = folder();
    let place = dir.path().join("later");
    let mut bench = ask(FileDialog::save("a.txt").starting_in(&place));
    assert!(bench.shows("Nothing to show here"));
    bench.press("Save");
    answered(&mut bench, &place.join("a.txt"));
}

#[test]
fn escape_and_cancel_leave_it() {
    for escape in [true, false] {
        let mut bench = ask(FileDialog::open().starting_in("/"));
        if escape {
            bench.key(Shortcut::Plain, Key::Escape);
        } else {
            bench.press("Cancel");
        }
        bench.settle();
        assert_eq!(bench.app().state.answers, [Answer::Cancelled], "{escape}");
        assert!(!bench.has("Cancel"));
    }
}
#[test]
fn a_long_folder_scrolls_inside_the_dialog() {
    let dir = tempfile::tempdir().unwrap();
    for n in 0..200 {
        std::fs::write(dir.path().join(format!("{n:03}.txt")), "").unwrap();
    }
    let mut bench = ask(FileDialog::save("new.txt").starting_in(dir.path()));
    let page = bench.part("Dismiss").rect;
    assert!(bench.part("Save").rect.bottom() < page.bottom());
    assert!(bench.part("Parent folder").rect.y > page.y);
    assert!(!bench.has("199.txt"), "only what is in view is drawn");
    bench.press("Save");
    answered(&mut bench, &dir.path().join("new.txt"));
}

#[test]
fn a_document_opened_by_the_answer_has_the_keyboard() {
    #[derive(Default)]
    struct Pad(Option<FileDialog>, String, Caret);
    let dir = folder();
    let dialog = FileDialog::open().starting_in(dir.path());
    let pad = Pad(Some(dialog), String::new(), Caret::default());
    let mut bench = Setup::new().size(900.0, 700.0).page(pad, |pad, ctx| {
        ctx.body(false, |ui| {
            ui.document(Document::new("pad", "Pad", 14.0), &mut pad.1, &mut pad.2);
        });
        if let Some(Answer::Chosen(path)) = FileDialog::answer(&mut pad.0, ctx) {
            pad.1 = std::fs::read_to_string(path).unwrap();
            pad.2.select(0, 0);
        }
    });
    bench.settle();
    bench.press("b.txt");
    bench.press("Open");
    bench.settle();
    bench.type_text("new ");
    assert_eq!(bench.app().state.1, "new b.txt");
}
