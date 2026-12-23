//! The page as the system's assistive technology reads it. It is made of what
//! every part of a frame said of itself, in the order they were drawn.
use super::asks::{actions, row_id};
use super::core::{Id, Kind, Region, State, ROOT};
use super::said::Said;
use crate::surface::Rect;
use crate::text::unicode::Row;
use accesskit::{
    Affine, Live, Node, NodeId, Role, TextDirection, TextPosition, TextSelection, Toggled, Tree,
    TreeUpdate,
};
use std::collections::{HashMap, HashSet};

/// The whole tree of the frame drawn last.
pub fn tree(s: &State, title: &str) -> TreeUpdate {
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
    let mut nodes = vec![(NodeId(ROOT), root)];
    for region in regions {
        let mut node = node(region);
        let mut inside = children.remove(&region.id).unwrap_or_default();
        let rows = rows(region, &mut node);
        inside.extend(rows.iter().map(|(id, _)| *id));
        node.set_children(inside);
        nodes.push((NodeId(region.id), node));
        nodes.extend(rows);
    }
    let focus = s.focus().map(|id| {
        let at = s.regions.iter().find(|region| region.id == id);
        at.and_then(|region| region.said.at)
            .filter(|at| seen.contains(at))
            .unwrap_or(id)
    });
    TreeUpdate {
        nodes,
        tree: Some(Tree::new(NodeId(ROOT))),
        focus: NodeId(focus.filter(|id| seen.contains(id)).unwrap_or(ROOT)),
    }
}

/// The words of a part as the rows that they stand in, for who goes through
/// them letter by letter. Says of `node` where the caret is.
fn rows(region: &Region, node: &mut Node) -> Vec<(NodeId, Node)> {
    if let Some(script) = &region.said.script {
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
        let rows = script.rows.iter().enumerate();
        return rows
            .map(|(at, words)| (row_id(region.id, at), row(words)))
            .collect();
    }
    if node.role() != Role::Label || region.name.is_empty() {
        return Vec::new();
    }
    // A label's rows are not kept, so it is one.
    let Rect {
        x,
        y,
        width,
        height,
    } = region.whole;
    let words = Row::plain(&region.name, 0, [x, y, width, height]);
    vec![(row_id(region.id, 0), row(&words))]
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
        Kind::Picture => Role::Image,
        Kind::Text | Kind::Value | Kind::Label => Role::Label,
        Kind::Ground => Role::Dialog,
        Kind::Capture => Role::Canvas,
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
