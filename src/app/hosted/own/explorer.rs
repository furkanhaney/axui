//! The files of a folder as a tree. What it lists, and what a click, a key or a
//! drop does, is `components::explorer`'s; this draws it and hears for it.
use super::brush::{Brush, MIDDLE, START};
use super::core::{id, layer, Core, Heard, Id, Kind, Response, ShownAt};
use super::fields::{edit, line};
use super::flow::Flow;
use super::icons;
use super::menu;
use super::nests::in_sight;
use super::pane::Pane;
use super::said::Role;
use super::scroll::{self, Bar, Ways};
use super::side;
use super::text::Face;
use crate::app::hosted::{Key, Shortcut};
use crate::components::explorer::{
    Act, Asked, Explorer, ExplorerResponse, Row, TreeKey, CHEVRON, EDGE_SCROLL, EXPLORER, ICON,
    ICON_SLOT, INDENT, PAD, ROW_HEIGHT, SCALE,
};
use crate::design::file_icons::{FileIcon, FileMark};
use crate::design::geometry::Radius;
use crate::design::icons::no_icons;
use crate::design::palette::{self, Color};
use crate::design::typography::{RealWeight, Token};
use crate::surface::{Point, Rect};
use std::path::PathBuf;
use std::time::Duration;

/// Where the pane's width and mode are kept.
fn file(tree: &Explorer) -> PathBuf {
    tree.pane_file.clone().unwrap_or_else(|| EXPLORER.file())
}

pub fn show(core: &Core, tree: &mut Explorer) -> ExplorerResponse {
    let mut response = ExplorerResponse::default();
    let (path, key) = (file(tree), tree.key.clone());
    response.mode = side::show(core, &EXPLORER, &path, &key, &mut |pane, _| {
        contents(pane, tree, &mut response);
    });
    response
}

/// Something else where the tree stands.
pub fn in_its_place(core: &Core, tree: &Explorer, draw: &mut dyn FnMut(&mut Pane<'_>)) {
    side::show(core, &EXPLORER, &file(tree), &tree.key, &mut |pane, _| {
        draw(pane);
    });
}

pub fn tree(pane: &mut Pane<'_>, tree: &mut Explorer) -> ExplorerResponse {
    let mut response = ExplorerResponse::default();
    let room = pane.left();
    let flow = Flow::down(room);
    let own = pane.next_id();
    let mut inside = Pane::new(pane.core, own, flow, pane.enabled);
    inside.clip = super::brush::overlap(room, pane.clip);
    contents(&mut inside, tree, &mut response);
    pane.flow.place(room.width, room.height);
    response
}

/// Does what is left to the host.
fn give(pane: &Pane<'_>, own: Id, asked: Asked) {
    pane.core.with(|s| {
        if asked.focus {
            s.focus_on(own);
        }
        if let Some(words) = asked.copy {
            s.clipboard.copy(words);
        }
    });
}

fn contents(pane: &mut Pane<'_>, tree: &mut Explorer, response: &mut ExplorerResponse) {
    let core = pane.core;
    let room = pane.flow.room;
    let own = id(0, ("explorer", &tree.key));
    tree.at_time(core.with(|s| s.now));
    // Under the rows: the empty space takes the keyboard and has the menu of
    // the folder itself.
    let ground = pane.sense_as(own, room, Kind::Tree, &tree.spoken(), false);
    if ground.began.is_some() {
        core.with(|s| s.focus_on(own));
    }
    tree.prepare();
    let mut rows = tree.rows();
    let mut acts = Vec::new();
    let quits = |tree: &Explorer| {
        tree.drag.is_some() && core.with(|s| s.take_key(&Shortcut::Plain, Key::Escape))
    };
    if quits(tree) {
        tree.drag = None;
    }
    let focused = core.with(|s| s.has_focus(own));
    if focused && tree.rename.is_none() {
        let (keys, text) = keys(core);
        tree.press(&keys, &text, &rows, &mut acts);
    }
    if let Some(chosen) = menu::context(core, own, &ground, &tree.root_menu()) {
        acts.push(tree.chosen_for_root(chosen));
    }
    if !acts.is_empty() {
        let asked = tree.apply(std::mem::take(&mut acts), response);
        give(pane, own, asked);
        rows = tree.rows();
    }

    let shown = tree.scroll_to(&rows);
    let list = id(own, "rows");
    let mut over_row = false;
    let ways = Ways::down(Bar::Floating);
    let tall = rows.len() as f32 * ROW_HEIGHT;
    let mut all = |pane: &mut Pane<'_>| {
        let all = pane.flow.place(room.width, tall);
        let place = |i: usize| Rect {
            y: all.y + i as f32 * ROW_HEIGHT,
            height: ROW_HEIGHT,
            ..all
        };
        if let Some(at) = shown {
            core.with(|s| (s.reveal, s.shown_at) = (Some(place(at)), ShownAt::Edge));
        }
        for i in in_sight(all.y, ROW_HEIGHT, rows.len(), pane.clip) {
            let mut line = Line {
                pane: &mut *pane,
                tree: &mut *tree,
                own,
                focused,
            };
            over_row |= line.draw(&rows[i], place(i), &mut acts);
        }
    };
    core.inside(own, || {
        scroll::show(pane, list, room, ways, &mut all);
    });
    let inside = core.with(|s| s.pointer().is_some_and(|at| room.contains(at)));
    tree.dragged_past(over_row, inside);
    if tree.drag.is_some() {
        scroll_at_the_edge(core, list, room);
    }
    let changed = !acts.is_empty();
    let asked = tree.apply(acts, response);
    give(pane, own, asked);
    let_go(core, tree, response);
    if changed || !response.changes.is_empty() {
        // The rows drawn are those from before it.
        core.with(|s| s.again(Duration::ZERO));
    }
    failure(pane, tree, room);
}

/// Scrolls while something is dragged near the top or the foot.
fn scroll_at_the_edge(core: &Core, list: Id, room: Rect) {
    const STEP: f32 = 8.0;
    core.with(|s| {
        let Some(at) = s
            .pointer()
            .filter(|at| at.x >= room.x && at.x <= room.right())
        else {
            return;
        };
        let by = if at.y < room.y + EDGE_SCROLL {
            -STEP
        } else if at.y > room.bottom() - EDGE_SCROLL {
            STEP
        } else {
            return;
        };
        // The next frame puts it back where the rows end.
        s.scrolls.entry(list).or_default().at.1 += by;
        s.again(Duration::ZERO);
    });
}

/// What is dragged goes with the pointer, or lands where it is let go.
fn let_go(core: &Core, tree: &mut Explorer, response: &mut ExplorerResponse) {
    let (released, held, copy) =
        core.with(|s| (s.released, s.stroke(), s.mods.command || s.held_keys[1]));
    let Some(words) = tree.dragging_words(copy) else {
        return;
    };
    if released {
        tree.drop_here(copy, response);
        return;
    }
    let Some(at) = held else {
        tree.drag = None;
        return;
    };
    core.with(|s| s.again(Duration::ZERO));
    core.on_layer(layer::TIP, || {
        let brush = Brush::new(core, core.with(|s| s.window()));
        popup(
            &brush,
            at.offset(14.0, 10.0),
            Face::plain(13.0),
            &words,
            None,
        );
    });
}

/// Words on a small ground of their own.
fn popup(brush: &Brush<'_>, corner: Point, face: Face, words: &str, ink: Option<Color>) {
    let pal = palette::current();
    let run = brush.lay_out(face, words, None);
    let rect = Rect {
        x: corner.x,
        y: corner.y,
        width: run.width + 16.0,
        height: run.height + 8.0,
    };
    brush.fill(rect, Radius::Inset.pt(), pal.panel);
    brush.outline(rect, Radius::Inset.pt(), 1.0, pal.edge);
    brush.put(&run, corner.offset(8.0, 4.0), ink.unwrap_or(pal.fg));
}

fn failure(pane: &Pane<'_>, tree: &mut Explorer, room: Rect) {
    let Some(words) = tree.failure() else { return };
    let pal = palette::current();
    let strip = Rect {
        y: room.bottom() - ROW_HEIGHT,
        height: ROW_HEIGHT,
        ..room
    };
    let brush = pane.brush().within(strip);
    brush.fill(strip, 0.0, pal.danger_wash);
    let at = Point::new(strip.x + PAD, strip.center().y);
    brush.text(at, START, Token::Metadata, words, pal.danger);
    pane.core.with(|s| s.again(Duration::from_millis(500)));
}

/// The keys the tree takes, and the letters of a name to go to.
fn keys(core: &Core) -> (Vec<TreeKey>, String) {
    let (plain, command) = (Shortcut::Plain, Shortcut::Command);
    let ways = [
        (&plain, Key::ArrowDown, TreeKey::Down),
        (&plain, Key::ArrowUp, TreeKey::Up),
        (&plain, Key::Home, TreeKey::Home),
        (&plain, Key::End, TreeKey::End),
        (&plain, Key::ArrowRight, TreeKey::Right),
        (&plain, Key::ArrowLeft, TreeKey::Left),
        (&plain, Key::Enter, TreeKey::Enter),
        (&plain, Key::F2, TreeKey::Rename),
        (&plain, Key::Delete, TreeKey::Trash),
        (&command, Key::Z, TreeKey::Undo),
        (&command, Key::C, TreeKey::Copy),
        (&command, Key::X, TreeKey::Cut),
        (&command, Key::V, TreeKey::Paste),
    ];
    core.with(|s| {
        let mut found = Vec::new();
        for (held, key, means) in ways {
            // A late frame may hear of several.
            let count = s.take_keys(held, key);
            found.extend(std::iter::repeat_n(means, count));
        }
        let mut text = String::new();
        s.heard.retain(|heard| {
            let Heard::Text(c) = heard else { return true };
            text.push(*c);
            false
        });
        (found, text)
    })
}

struct Line<'p, 'a, 't> {
    pane: &'p mut Pane<'a>,
    tree: &'t mut Explorer,
    /// The tree's own id, which has the keyboard for every row.
    own: Id,
    focused: bool,
}

impl Line<'_, '_, '_> {
    /// Answers whether the pointer is over it.
    fn draw(&mut self, row: &Row, rect: Rect, acts: &mut Vec<Act>) -> bool {
        let core = self.pane.core;
        let own = id(self.own, ("row", &row.path, self.tree.names(row)));
        let mut response = self.pane.sense_as(own, rect, Kind::Label, &row.name, false);
        let chosen = self.tree.is_selected(row);
        core.with(|s| {
            s.mark(Some(chosen));
            s.say(own, |said| {
                said.role = Some(Role::TreeItem);
                said.presses = Explorer::is_entry(row);
                said.of = said.presses.then_some(self.own);
                said.menu = said.presses;
                said.level = Some(row.depth);
                said.open = row.is_dir.then_some(row.open);
            });
            if chosen {
                s.say(self.own, |said| said.at = Some(own));
            }
        });
        let clip = self.pane.clip;
        let here = core.with(|s| {
            s.pointer()
                .is_some_and(|at| rect.contains(at) && clip.contains(at))
        });
        let ground = Rect {
            x: rect.x + 4.0,
            y: rect.y + 1.0,
            width: rect.width - 8.0,
            height: rect.height - 2.0,
        };
        self.ground(row, ground, response.hover.is_some());
        if row.note {
            let at = Point::new(rect.x + PAD + indent(row) + CHEVRON, rect.center().y);
            let face = Face::scaled(Token::Metadata, SCALE);
            let faint = palette::current().fg_faint;
            self.pane.brush().text(at, START, face, &row.name, faint);
            return here;
        }
        self.words(row, rect, acts);
        if !Explorer::is_entry(row) {
            return here;
        }

        if response.began.is_some() && !self.tree.names(row) {
            core.with(|s| s.focus_on(self.own));
        }
        if core.with(|s| s.went_far()) {
            // It was dragged, and not clicked.
            response.click = None;
        }
        if let Some(at) = response.click {
            let on_chevron = at.x < rect.x + PAD + indent(row) + CHEVRON;
            self.tree.clicked(row, on_chevron, response.double, acts);
        }
        let asked = core.with(|s| s.asked_to(own));
        if asked || response.other_click.is_some() {
            acts.push(Act::Select(row.path.clone()));
        }
        self.menu(row, own, &response, acts);
        let starts = core.with(|s| s.began_to_drag() && s.dragged(own).is_some());
        if starts && self.tree.rename.is_none() {
            acts.push(Act::StartDrag(row.path.clone()));
        }
        if here && self.tree.dragged_over(row) {
            core.with(|s| s.again(Duration::ZERO));
        }
        here
    }

    fn menu(&self, row: &Row, own: Id, response: &Response, acts: &mut Vec<Act>) {
        let core = self.pane.core;
        let open = core.with(|s| s.context.is_some_and(|(on, _)| on == own));
        if !open && response.other_click.is_none() {
            return;
        }
        if let Some(chosen) = menu::context(core, own, response, &self.tree.row_menu(row)) {
            acts.push(Act::Menu(row.path.clone(), row.is_dir, chosen));
        }
    }

    /// Where a drop would land, what is chosen, or what the pointer is on.
    fn ground(&self, row: &Row, rect: Rect, pointed: bool) {
        let pal = palette::current();
        let brush = self.pane.brush();
        let radius = Radius::Inset.pt();
        if self.tree.lands_on(row) {
            brush.fill(rect, radius, pal.accent_soft);
            brush.outline(rect, radius, 1.0, pal.accent);
        } else if self.tree.is_selected(row) {
            brush.fill(rect, radius, pal.selected_ground());
            if self.focused {
                brush.outline(rect, radius, 1.0, pal.accent.gamma_multiply(0.6));
            }
        } else if pointed && self.tree.drag.is_none() {
            brush.fill(rect, radius, pal.hover_ground());
        }
    }

    /// Its guides, chevron and picture, then its name or the field for it.
    fn words(&mut self, row: &Row, rect: Rect, acts: &mut Vec<Act>) {
        let pal = palette::current();
        let brush = self.pane.brush();
        let middle = rect.center().y;
        for level in 1..row.depth {
            let x = rect.x + PAD + (level - 1) as f32 * INDENT + CHEVRON / 2.0;
            let (from, to) = (Point::new(x, rect.y), Point::new(x, rect.bottom()));
            brush.line(from, to, 1.0, pal.fg_faint.gamma_multiply(0.35));
        }
        let mut x = rect.x + PAD + indent(row);
        if row.is_dir {
            let at = Point::new(x + CHEVRON / 2.0, middle);
            chevron(&brush, at, row.open, pal.fg_dim);
        }
        x += CHEVRON;
        let (icon, pale) = self.tree.picture(row);
        let color = icon.color(pal);
        let color = if pale {
            color.gamma_multiply(0.45)
        } else {
            color
        };
        let at = Point::new(x + ICON_SLOT / 2.0, middle);
        picture(&brush, Rect::centered(at, ICON, ICON), icon, color);
        x += ICON_SLOT + 4.0;
        if self.tree.names(row) {
            let field = Rect {
                x,
                y: rect.y + 3.0,
                width: (rect.right() - 6.0 - x).max(1.0),
                height: rect.height - 6.0,
            };
            self.name(field, acts);
            return;
        }
        let ink = if pale {
            pal.fg_faint
        } else if self.tree.is_selected(row) {
            pal.fg
        } else {
            pal.fg_dim
        };
        let face = Face::scaled(Token::Body, SCALE);
        brush.text(Point::new(x, middle), START, face, &row.name, ink);
    }

    /// The field a name is typed in.
    fn name(&mut self, rect: Rect, acts: &mut Vec<Act>) {
        const PAD: f32 = 4.0;
        let core = self.pane.core;
        let own = id(self.own, "name");
        let Some(rename) = &mut self.tree.rename else {
            return;
        };
        let response = self.pane.sense_as(own, rect, Kind::Field, "Name", false);
        if std::mem::take(&mut rename.fresh) {
            let mut editor = super::editor::Editor::new(&rename.text);
            editor.select(0, rename.stem());
            core.with(|s| {
                s.fields.insert(own, editor);
                s.focus_on(own);
                s.out.unsettled = true;
            });
        }
        let quits = |heard: &Heard| matches!(heard, Heard::Key(press) if press.key == Key::Escape);
        let quit = core.with(|s| s.has_focus(own) && s.heard.iter().any(quits));
        let pal = palette::current();
        let radius = Radius::Inset.pt();
        let brush = self.pane.brush();
        brush.fill(rect, radius, pal.well);
        let mut style = line("");
        style.face = Face::scaled(Token::Body, SCALE);
        let tall = style.face.line.unwrap_or(rect.height).min(rect.height);
        let lane = Rect::centered(rect.center(), rect.width - 2.0 * PAD, tall);
        let edited = edit(self.pane, own, &response, lane, &style, &mut rename.text);
        let complaint = rename.complaint();
        let edge = if complaint.is_some() {
            pal.danger
        } else {
            pal.accent
        };
        brush.outline(rect, radius, 1.0, edge);
        if let Some(words) = &complaint {
            core.on_layer(layer::TIP, || {
                let brush = Brush::new(core, core.with(|s| s.window()));
                let corner = Point::new(rect.x, rect.bottom() + 4.0);
                popup(
                    &brush,
                    corner,
                    Token::Metadata.into(),
                    words,
                    Some(pal.danger),
                );
            });
        }
        let fine = rename.problem().is_none();
        if quit || edited.left && !edited.submitted && !fine {
            acts.push(Act::Cancel);
        } else if fine && (edited.submitted || edited.left) {
            acts.push(Act::Commit);
        } else if edited.submitted {
            core.with(|s| s.focus_on(own));
        }
    }
}

/// How far a row is set in.
fn indent(row: &Row) -> f32 {
    row.depth.saturating_sub(1) as f32 * INDENT
}

fn chevron(brush: &Brush<'_>, at: Point, open: bool, ink: Color) {
    const S: f32 = 3.5;
    if no_icons() {
        return;
    }
    let points = if open {
        [
            at.offset(-S, -S / 2.0),
            at.offset(0.0, S / 2.0),
            at.offset(S, -S / 2.0),
        ]
    } else {
        [
            at.offset(-S / 2.0, -S),
            at.offset(S / 2.0, 0.0),
            at.offset(-S / 2.0, S),
        ]
    };
    brush.path(&points, false, 1.4, ink);
}

/// What kind of file it is, in a square.
pub fn picture(brush: &Brush<'_>, rect: Rect, icon: FileIcon, ink: Color) {
    match icon.mark {
        FileMark::Icon(icon) => icons::draw(brush, rect, icon, ink),
        FileMark::Badge(_) if no_icons() => {}
        FileMark::Badge(words) => {
            let scale = FileIcon::badge_scale(words);
            let mut face = Face::plain(rect.height * scale);
            face.weight = RealWeight::SemiBold.value();
            brush.text(rect.center(), MIDDLE, face, words, ink);
        }
    }
}
