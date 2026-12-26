//! What a screen reader is told of a page, as the bench gives it to a test.
use super::{rect_of, Kind, Part};
use crate::testing::accessibility::{fits_screen_faults, text_fits_screen_faults};
use accesskit::{Node, NodeId, Role, Toggled, TreeUpdate};
use std::collections::BTreeMap;

/// What leaves a page of this size, or is on top of something else.
pub(super) fn fit_faults(tree: &TreeUpdate, size: (f32, f32)) -> Vec<String> {
    let screen = rect_of(0.0, 0.0, size.0, size.1);
    let mut faults = fits_screen_faults(tree, screen);
    faults.extend(text_fits_screen_faults(tree, screen));
    faults
}

/// What a screen reader hears, in the page's order.
pub(super) fn parts(tree: &TreeUpdate) -> Vec<Part> {
    let nodes: BTreeMap<NodeId, &Node> = tree.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let mut found = Vec::new();
    let mut waiting = Vec::new();
    waiting.extend(tree.tree.as_ref().map(|tree| tree.root));
    let mut met = std::collections::BTreeSet::new();
    while let Some(id) = waiting.pop() {
        let Some(node) = nodes.get(&id).filter(|_| met.insert(id)) else {
            continue;
        };
        waiting.extend(node.children().iter().rev());
        if !node.is_hidden() {
            let mut part = part(id, node, &nodes, tree.focus);
            // The window has it when nothing on the page does.
            part.focused &= !matches!(node.role(), Role::Window);
            found.push(part);
        }
    }
    found
}

fn part(id: NodeId, node: &Node, nodes: &BTreeMap<NodeId, &Node>, focus: NodeId) -> Part {
    let kind = kind(node.role());
    let written = matches!(kind, Kind::Words | Kind::Heading);
    let owned = |words: Option<&str>| words.map(str::to_owned);
    let labels = || {
        let labels = node.labelled_by().iter().filter_map(|id| nodes.get(id));
        let words = labels.filter_map(|label| label.value().or(label.label()));
        words.collect::<Vec<_>>().join(" ")
    };
    let named_by_it = written && node.label().is_none();
    let name = match node.label() {
        Some(name) => name.to_owned(),
        None if written => node.value().unwrap_or_default().to_owned(),
        None => labels(),
    };
    let on = match node.toggled() {
        Some(is) => Some(is == Toggled::True),
        None => node.is_selected(),
    };
    let rect = node.bounds().map_or(rect_of(0.0, 0.0, 0.0, 0.0), |b| {
        let (width, height) = (b.x1 - b.x0, b.y1 - b.y0);
        rect_of(b.x0 as f32, b.y0 as f32, width as f32, height as f32)
    });
    Part {
        own: id.0,
        kind,
        name,
        value: owned(node.value()).filter(|_| !named_by_it),
        number: node.numeric_value(),
        about: owned(node.description()),
        keys: owned(node.keyboard_shortcut()),
        rect,
        on,
        open: node.is_expanded(),
        focused: id == focus,
        off: node.is_disabled(),
        modal: node.is_modal(),
        level: node.level(),
    }
}

fn kind(role: Role) -> Kind {
    match role {
        Role::Button | Role::DefaultButton | Role::DisclosureTriangle => Kind::Button,
        Role::RadioButton | Role::MenuItemRadio => Kind::Choice,
        Role::CheckBox | Role::Switch | Role::MenuItemCheckBox => Kind::Check,
        Role::Link => Kind::Link,
        Role::TextInput
        | Role::MultilineTextInput
        | Role::PasswordInput
        | Role::SearchInput
        | Role::Document => Kind::Field,
        Role::ComboBox | Role::EditableComboBox => Kind::Picker,
        Role::Slider | Role::ScrollBar | Role::Splitter => Kind::Slider,
        Role::SpinButton => Kind::Number,
        Role::Tab => Kind::Tab,
        Role::ListItem | Role::ListBoxOption | Role::TreeItem => Kind::Entry,
        Role::MenuItem => Kind::MenuItem,
        Role::Label | Role::Paragraph | Role::Status | Role::Alert => Kind::Words,
        Role::Heading => Kind::Heading,
        Role::Image => Kind::Image,
        Role::ProgressIndicator | Role::Meter => Kind::Meter,
        Role::Row => Kind::Row,
        Role::Cell | Role::ColumnHeader | Role::RowHeader => Kind::Cell,
        Role::Table | Role::Grid | Role::TreeGrid => Kind::Table,
        Role::Dialog | Role::AlertDialog => Kind::Dialog,
        _ => Kind::Other,
    }
}
