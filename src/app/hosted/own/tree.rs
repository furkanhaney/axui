//! The page as the system's assistive technology reads it. It is made of what
//! every part of a frame said of itself, in the order they were drawn. Only
//! what is not as it was the time before is told again, as a page may hold
//! thousands of rows of words.
use super::asks::{actions, row_id};
use super::core::{Id, Kind, Region, State, ROOT};
use super::said::{Said, Script};
use crate::surface::Rect;
use crate::text::unicode::Row;
use accesskit::{
    Affine, Live, Node, NodeId, Role, TextDirection, TextPosition, TextSelection, Toggled, Tree,
    TreeUpdate,
};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The whole tree of the frame drawn last.
#[cfg(any(test, feature = "accesskit"))]
pub fn tree(s: &State, title: &str) -> TreeUpdate {
    Known::default().news(s, title)
}

/// What the system has been told. Start with an empty one whenever it begins
/// to listen: it then knows nothing.
#[derive(Default)]
pub struct Known {
    nodes: HashMap<NodeId, Node>,
    /// The rows of parts that keep theirs, which are told apart from the nodes
    /// so that none has to be made for one that stays.
    rows: HashMap<Id, Rc<Vec<Row>>>,
}
impl Known {
    /// What changed since the last call in the tree of the frame drawn last.
    pub fn news(&mut self, s: &State, title: &str) -> TreeUpdate {
        let mut known = std::mem::take(self);
        let mut news = Vec::new();
        let mut tell = |id: NodeId, node: Node| {
            let old = known.nodes.remove(&id);
            if old.as_ref() != Some(&node) {
                news.push((id, node.clone()));
            }
            self.nodes.insert(id, node);
        };
        let mut seen = HashSet::from([ROOT]);
        let heard = |region: &&Region| {
            let silent = region.name.is_empty() && region.said == Said::default();
            let ground = matches!(region.kind, Kind::Label | Kind::Ground);
            !(silent && ground || region.said.unheard)
        };
        // `raise` may have moved a region to answer the pointer first.
        let mut regions: Vec<&Region> = s.regions.iter().filter(heard).collect();
        regions.sort_by_key(|region| region.place);
        regions.retain(|region| seen.insert(region.id));

        let mut children: HashMap<Id, Vec<NodeId>> = HashMap::new();
        for region in &regions {
            // What stands in a part that is not heard is heard where that stands.
            let parent = Some(region.parent).filter(|id| seen.contains(id));
            let inside = children.entry(parent.unwrap_or(ROOT)).or_default();
            inside.push(NodeId(region.id));
        }

        let mut root = Node::new(Role::Window);
        root.set_label(title);
        root.set_bounds(bounds(s.window()));
        root.set_transform(Affine::scale(f64::from(s.scale)));
        root.set_children(children.remove(&ROOT).unwrap_or_default());
        tell(NodeId(ROOT), root);
        let mut kept = Vec::new();
        for &region in &regions {
            let mut node = node(region);
            let mut inside = children.remove(&region.id).unwrap_or_default();
            if let Some(script) = &region.said.script {
                inside.extend(told_rows(region, script, &mut node));
                kept.push((region.id, script.rows.clone()));
            } else if node.role() == Role::Label && !region.name.is_empty() {
                // A label's rows are not kept, so it is one.
                let Rect {
                    x,
                    y,
                    width,
                    height,
                } = region.whole;
                let words = Row::plain(&region.name, 0, [x, y, width, height]);
                let id = row_id(region.id, 0);
                inside.push(id);
                tell(id, row(&words));
            }
            node.set_children(inside);
            tell(NodeId(region.id), node);
        }
        for (part, rows) in kept {
            let old = known.rows.get(&part);
            if !old.is_some_and(|old| Rc::ptr_eq(old, &rows)) {
                for (at, words) in rows.iter().enumerate() {
                    let old = old.and_then(|old| old.get(at));
                    if !old.is_some_and(|old| old.sounds_like(words)) {
                        news.push((row_id(part, at), row(words)));
                    }
                }
            }
            self.rows.insert(part, rows);
        }
        let focus = s.focus().map(|id| {
            let at = s.regions.iter().find(|region| region.id == id);
            at.and_then(|region| region.said.at)
                .filter(|at| seen.contains(at))
                .unwrap_or(id)
        });
        TreeUpdate {
            nodes: news,
            tree: Some(Tree::new(NodeId(ROOT))),
            focus: NodeId(focus.filter(|id| seen.contains(id)).unwrap_or(ROOT)),
        }
    }
}

/// The names of the rows that the words of a part stand in, for who goes
/// through them letter by letter. Says of `node` where they are and where the
/// caret is.
fn told_rows(region: &Region, script: &Script, node: &mut Node) -> Vec<NodeId> {
    // Its rows count from the corner of its words, and then so must it.
    let (x, y) = script.corner;
    let whole = region.whole;
    node.set_transform(Affine::translate((f64::from(x), f64::from(y))));
    node.set_bounds(bounds(Rect {
        x: whole.x - x,
        y: whole.y - y,
        ..whole
    }));
    if let Some((from, at)) = script.chosen {
        let place = |byte| {
            let (row, letter) = script.at(byte);
            TextPosition {
                node: row_id(region.id, row),
                character_index: letter,
            }
        };
        node.set_text_selection(TextSelection {
            anchor: place(from),
            focus: place(at),
        });
    }
    let rows = 0..script.rows.len();
    rows.map(|at| row_id(region.id, at)).collect()
}

fn row(words: &Row) -> Node {
    let mut node = Node::new(Role::TextRun);
    let [x, y, width, height] = words.place;
    node.set_bounds(bounds(Rect {
        x,
        y,
        width,
        height,
    }));
    node.set_text_direction(if words.back {
        TextDirection::RightToLeft
    } else {
        TextDirection::LeftToRight
    });
    node.set_value(words.words.as_str());
    node.set_character_lengths(words.letters.as_slice());
    node.set_word_lengths(words.runs.as_slice());
    if let Some((starts, widths)) = &words.spots {
        node.set_character_positions(starts.as_slice());
        node.set_character_widths(widths.as_slice());
    }
    node
}

fn bounds(rect: Rect) -> accesskit::Rect {
    let side = f64::from;
    accesskit::Rect::new(
        side(rect.x),
        side(rect.y),
        side(rect.right()),
        side(rect.bottom()),
    )
}

/// What a kind is where nothing else was said.
fn role(kind: Kind) -> Role {
    match kind {
        Kind::Button => Role::Button,
        Kind::Field => Role::TextInput,
        Kind::Document => Role::MultilineTextInput,
        Kind::Bar => Role::ScrollBar,
        Kind::Slider => Role::Slider,
        Kind::Tree => Role::Tree,
        Kind::Picture | Kind::Target => Role::Image,
        Kind::Text | Kind::Value | Kind::Label => Role::Label,
        Kind::Ground => Role::Dialog,
        Kind::Capture | Kind::Cells => Role::Canvas,
        Kind::Group => Role::GenericContainer,
    }
}

fn node(region: &Region) -> Node {
    let said = &region.said;
    let mut node = Node::new(said.role.unwrap_or(role(region.kind)));
    node.set_bounds(bounds(region.whole));
    // A paragraph is heard as what is in it.
    if !region.name.is_empty() && node.role() != Role::Paragraph {
        // A label is its words; anything else has a name.
        if node.role() == Role::Label {
            node.set_value(region.name.as_str());
        } else {
            node.set_label(region.name.as_str());
        }
    }
    if let Some(value) = &said.value {
        node.set_value(value.as_str());
    }
    // One that only repeats the name is no news.
    if let Some(hint) = said.hint.as_ref().filter(|hint| **hint != region.name) {
        node.set_placeholder(hint.as_str());
    }
    if let Some(about) = &said.about {
        node.set_description(about.as_str());
    }
    if let Some(keys) = &said.keys {
        node.set_keyboard_shortcut(keys.as_str());
    }
    if let Some(on) = region.chosen {
        // One of a list is selected; a control is on or off.
        match node.role() {
            Role::ListBoxOption | Role::Row | Role::TreeItem => node.set_selected(on),
            _ => node.set_toggled(Toggled::from(on)),
        }
    }
    if let Some(open) = said.open {
        node.set_expanded(open);
    }
    if said.fixed {
        node.set_read_only();
    }
    if said.live {
        node.set_live(Live::Polite);
    }
    if said.modal {
        node.set_modal();
    }
    if let Some(number) = said.number {
        node.set_numeric_value(number.now);
        node.set_min_numeric_value(number.least);
        node.set_max_numeric_value(number.most);
        if number.step > 0.0 {
            node.set_numeric_value_step(number.step);
        }
    }
    if let Some(scroll) = said.scroll {
        node.set_clips_children();
        node.set_scroll_x(f64::from(scroll.at.0));
        node.set_scroll_x_min(0.0);
        node.set_scroll_x_max(f64::from(scroll.most.0));
        node.set_scroll_y(f64::from(scroll.at.1));
        node.set_scroll_y_min(0.0);
        node.set_scroll_y_max(f64::from(scroll.most.1));
    }
    if let Some(level) = said.level {
        node.set_level(level);
    }
    if let Some((rows, columns)) = said.table {
        node.set_row_count(rows);
        node.set_column_count(columns);
    }
    if let Some((row, column)) = said.cell {
        node.set_row_index(row);
        if let Some(column) = column {
            node.set_column_index(column);
        }
    }
    if said.off || !region.enabled && region.kind != Kind::Group {
        node.set_disabled();
    }
    for action in actions(region) {
        node.add_action(action);
    }
    node
}
