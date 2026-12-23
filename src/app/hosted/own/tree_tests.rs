//! The page as it is heard, beside the desktop's own tree of the same page.
use super::tests::{key, Bench, ENTER, TAB};
use super::tree::tree;
use crate::app::hosted::*;
use accesskit::{NodeId, Role, TreeUpdate};

/// Where ours is not the desktop's, and why.
const KNOWN: &[&str] = &[
    // A link says that it is one.
    r#"words: "the guide" role: Label -> Link"#,
    r#"buttons: "A link" role: Label -> Link"#,
    // What belongs together is one part.
    r#"words: - Label "Size""#,
    r#"words: - Label "4 KB""#,
    r#"words: - Label "Ctrl+N""#,
    r#"words: - Label "New""#,
    r#"words: + Label "Size: 4 KB""#,
    r#"words: + Label "Ctrl+N: New""#,
    // The slider has the name already, and the row says its note itself.
    r#"numbers: - Label "Slider""#,
    r#"rows: - Label "12""#,
    // Nothing to press.
    r#"words: "games: 5, won: 2" role: Button -> Label"#,
    r#"pictures: "Chart" role: Button -> Image"#,
    // More is known of it.
    r#"settings: "Switch" on: None -> Some(true)"#,
    r#"settings: "Slider line" value: None -> Some("On")"#,
    r#"numbers: "Amount" value: None -> Some("30 %")"#,
    r#"numbers: "Position" value: None -> Some("20 s")"#,
    r#"numbers: "Stops" value: None -> Some("Fast")"#,
    r#"pictures: "Level 3, 5 of 24" number: None -> Some((5.0, 0.0, 24.0))"#,
    r#"fields: "Document" role: TextInput -> MultilineTextInput"#,
    r#"pictures: "Target" role: Unknown -> Image"#,
    r#"pictures: "Readout" role: Unknown -> Status"#,
    r#"window: "Resize sidebar" role: Button -> Splitter"#,
    r#"nested: + ScrollBar "Vertical scrollbar""#,
    r#"nested: + ScrollBar "Vertical scrollbar""#,
    // They open something, and are not on or off.
    r#"numbers: "Color" on: Some(false) -> None"#,
    r#"numbers: "Clear color" on: Some(false) -> None"#,
    // Its words are its name.
    r#"numbers: "Spoken" value: Some("Spoken") -> None"#,
    // The desktop lays out two rows more than are in sight.
    r#"nested: - Label "line 3""#,
    r#"nested: - Label "line 4""#,
    // What is beside it is no part of it; Escape puts it away.
    r#"sheet: - Button "Dismiss""#,
    r#"dialog: - Button "Dismiss""#,
];

/// The same page on both, once it has settled: the desktop's, then ours.
pub fn both(mut draw: impl FnMut(&Context<'_>)) -> [TreeUpdate; 2] {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    crate::design::typography::install_fonts(&ctx);
    let mut theirs = None;
    for _ in 0..3 {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(700.0, 900.0),
            )),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| draw(&Context::from(ctx)));
        theirs = out.platform_output.accesskit_update;
    }
    let mut bench = Bench::new();
    bench.size = (700.0, 900.0);
    bench.core.with(|s| s.heard_out = true);
    for _ in 0..4 {
        bench.frame(&[], |ctx| draw(ctx));
    }
    let ours = bench.core.with(|s| tree(s, "Page"));
    [theirs.expect("a tree"), ours]
}

/// What the two say of the same part.
#[derive(Clone, Debug, PartialEq)]
struct Heard {
    name: String,
    role: Role,
    value: Option<String>,
    on: Option<bool>,
    number: Option<(f64, f64, f64)>,
    off: bool,
}

/// Every part with something to say, in reading order. What only holds others
/// is left out: that differs on purpose.
fn heard(tree: &TreeUpdate) -> Vec<Heard> {
    fn walk(tree: &TreeUpdate, id: NodeId, out: &mut Vec<Heard>) {
        let (_, node) = tree
            .nodes
            .iter()
            .find(|(own, _)| *own == id)
            .expect("a child");
        let label = node.label().filter(|name| !name.is_empty());
        let name = label.or(node.value()).unwrap_or_default();
        let holds = matches!(
            node.role(),
            Role::Window | Role::Dialog | Role::Group | Role::TextRun
        );
        if !name.is_empty() && !holds {
            let ends = || Some((node.min_numeric_value()?, node.max_numeric_value()?));
            let on = |toggled| toggled == accesskit::Toggled::True;
            out.push(Heard {
                name: name.to_owned(),
                role: node.role(),
                value: label.and(node.value()).map(str::to_owned),
                on: node.toggled().map(on),
                number: node
                    .numeric_value()
                    .zip(ends())
                    .map(|(n, (a, b))| (n, a, b)),
                off: node.is_disabled(),
            });
        }
        for &child in node.children() {
            walk(tree, child, out);
        }
    }
    let mut out = Vec::new();
    walk(tree, tree.tree.as_ref().expect("a root").root, &mut out);
    out
}

/// One line for each way in which ours is not the desktop's.
fn differences(theirs: &[Heard], ours: &[Heard]) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = ours.to_vec();
    for a in theirs {
        let same = |b: &Heard| b.name == a.name && b.role == a.role;
        let near = |b: &Heard| b.name == a.name;
        let at = rest
            .iter()
            .position(same)
            .or_else(|| rest.iter().position(near));
        let Some(at) = at else {
            out.push(format!("- {:?} {:?}", a.role, a.name));
            continue;
        };
        let b = rest.remove(at);
        let name = &a.name;
        let mut differs = |what: &str, a: String, b: String| {
            if a != b {
                out.push(format!("{name:?} {what}: {a} -> {b}"));
            }
        };
        differs("role", format!("{:?}", a.role), format!("{:?}", b.role));
        differs("value", format!("{:?}", a.value), format!("{:?}", b.value));
        differs("on", format!("{:?}", a.on), format!("{:?}", b.on));
        differs(
            "number",
            format!("{:?}", a.number),
            format!("{:?}", b.number),
        );
        differs("off", a.off.to_string(), b.off.to_string());
    }
    out.extend(rest.iter().map(|b| format!("+ {:?} {:?}", b.role, b.name)));
    out
}

#[test]
fn it_says_what_the_desktop_says_but_for_these() {
    let mut found = Vec::new();
    for (page, mut draw) in super::tree_pages::all() {
        let [theirs, ours] = both(&mut *draw);
        for line in differences(&heard(&theirs), &heard(&ours)) {
            found.push(format!("{page}: {line}"));
        }
    }
    let mut known = KNOWN.to_vec();
    known.sort_unstable();
    found.sort_unstable();
    assert_eq!(found, known);
}

/// Roles and names, each set in under what holds it.
fn shape(tree: &TreeUpdate) -> String {
    fn walk(tree: &TreeUpdate, id: NodeId, deep: usize, out: &mut String) {
        let (_, node) = tree
            .nodes
            .iter()
            .find(|(own, _)| *own == id)
            .expect("a child");
        if node.role() == Role::TextRun {
            return;
        }
        let name = node.label().or(node.value()).unwrap_or_default();
        let line = format!("{}{:?} {name}", "  ".repeat(deep), node.role());
        *out += line.trim_end();
        out.push('\n');
        for &child in node.children() {
            walk(tree, child, deep + 1, out);
        }
    }
    let mut out = String::new();
    let root = tree.tree.as_ref().expect("a root");
    walk(tree, root.root, 0, &mut out);
    out
}

fn ours(bench: &Bench) -> TreeUpdate {
    bench.core.with(|s| tree(s, "Page"))
}

fn page(name: &str) -> impl FnMut(&Context<'_>) {
    let mut pages = super::tree_pages::all().into_iter();
    pages.find(|(page, _)| *page == name).expect("a page").1
}

#[test]
fn a_sheet_and_a_table_hold_what_is_in_them() {
    let mut bench = Bench::new();
    let mut draw = page("sheet");
    for _ in 0..3 {
        bench.frame(&[], |ctx| draw(ctx));
    }
    let sheet = "\
Window Page
  Button Under
  Dialog Sheet
    Button Close
    ScrollView
      Button On it
";
    assert_eq!(shape(&ours(&bench)), sheet);

    let mut draw = page("table");
    for _ in 0..3 {
        bench.frame(&[], |ctx| draw(ctx));
    }
    let tree = ours(&bench);
    let all = shape(&tree);
    let begins = "\
Window Page
  Table
    ScrollView
      Row
        Button Name, sorted ascending
        Button Size
      ScrollView
        Row
          Cell
            Label 0/0
          Cell
            Label 0/1
        Row
";
    assert!(all.starts_with(begins), "{all}");
    let chosen = tree
        .nodes
        .iter()
        .find(|(_, node)| node.is_selected() == Some(true));
    let (_, chosen) = chosen.expect("a chosen row");
    assert_eq!((chosen.role(), chosen.row_index()), (Role::Row, Some(2)));
}

#[test]
fn an_open_choice_is_a_list_with_the_chosen_one_marked() {
    let mut bench = Bench::new();
    let mut frame = |events: &[_]| {
        bench.page(events, false, |ui| {
            ui.choice("Colour", &["Red", "Blue"], Some(1), "None");
        });
        ours(&bench)
    };
    frame(&[]);
    frame(&[key(TAB)]);
    frame(&[key(ENTER)]);
    frame(&[]);
    let tree = frame(&[]);
    let list = "\
Window Page
  ComboBox Colour
  ListBox Colour
    ScrollView
      ListBoxOption Red
      ListBoxOption Blue
";
    assert_eq!(shape(&tree), list);
    let selected = |name: &str| {
        let named = |(_, node): &&(NodeId, accesskit::Node)| {
            node.label() == Some(name) && node.role() == Role::ListBoxOption
        };
        tree.nodes
            .iter()
            .find(named)
            .and_then(|(_, node)| node.is_selected())
    };
    assert_eq!(
        (selected("Red"), selected("Blue")),
        (Some(false), Some(true))
    );
}

#[test]
fn a_dialog_says_what_it_is_called() {
    let called = |show: &dyn Fn(&Context<'_>)| {
        let mut bench = Bench::new();
        for _ in 0..2 {
            bench.frame(&[], show);
        }
        let tree = bench.core.with(|s| super::tree::tree(s, ""));
        let mut nodes = tree.nodes.iter();
        let (_, node) = nodes.find(|(_, n)| n.is_modal()).expect("a dialog");
        node.label().map(str::to_owned)
    };
    let name = called(&|page| {
        page.dialog_named("ask", "Leave", 200., |ui| ui.heading("Sure?"));
    });
    assert_eq!(name.as_deref(), Some("Leave"));
    let name = called(&|page| {
        page.dialog("ask", 200., |ui| {
            ui.text(Token::SectionTitle, "Sure?");
            ui.heading("Not this");
        });
    });
    assert_eq!(name.as_deref(), Some("Sure?"));
    let name = called(&|page| {
        page.dialog("ask", 200., |ui| {
            ui.label("Expected");
            ui.heading("e");
        });
    });
    assert_eq!(name, None);
}
