//! The page as the system's assistive technology reads it. It is made of what
//! every part of a frame said of itself, in the order they were drawn.
use super::asks::actions;
use super::core::{Id, Kind, Region, State, ROOT};
use super::said::Said;
use crate::surface::Rect;
use accesskit::{Affine, Live, Node, NodeId, Role, Toggled, Tree, TreeUpdate};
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
        node.set_children(children.remove(&region.id).unwrap_or_default());
        nodes.push((NodeId(region.id), node));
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
