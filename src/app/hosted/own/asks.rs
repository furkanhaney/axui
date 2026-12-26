//! What assistive technology asks of a part: to be pressed, to have the
//! keyboard, to take a value. Each ask has a frame of its own, in which the
//! part answers as if the person had done it.
use super::core::{id, Id, Kind, Region, Response, State};
use super::said::Script;
use crate::surface::{Point, Rect};
use accesskit::{Action, ActionData, ActionRequest, NodeId, Role, TextPosition};
use std::time::Duration;

/// What can be asked of a part.
pub fn actions(region: &Region) -> Vec<Action> {
    let said = &region.said;
    if region.kind == Kind::Group {
        let far = |most: f32, ways: [Action; 2]| ways.into_iter().filter(move |_| most > 0.0);
        let most = said.scroll.map_or((0.0, 0.0), |scroll| scroll.most);
        let across = far(most.0, [Action::ScrollLeft, Action::ScrollRight]);
        return across
            .chain(far(most.1, [Action::ScrollUp, Action::ScrollDown]))
            .collect();
    }
    let mut can = vec![Action::ScrollIntoView];
    if !region.enabled {
        return can;
    }
    // Tab reaches it, also one that says why it cannot be used.
    if region.focusable || said.of.is_some() {
        can.push(Action::Focus);
    }
    if said.off {
        return can;
    }
    let pressed = matches!(region.kind, Kind::Button | Kind::Capture | Kind::Cells);
    if pressed || region.kind.types() || said.presses {
        can.push(Action::Click);
    }
    match said.open {
        Some(true) => can.push(Action::Collapse),
        Some(false) => can.push(Action::Expand),
        None => {}
    }
    if said.menu {
        can.push(Action::ShowContextMenu);
    }
    if said.number.is_some_and(|number| number.step > 0.0) {
        can.extend([Action::Increment, Action::Decrement]);
    }
    if moves(region) || region.kind.types() && !said.fixed {
        can.push(Action::SetValue);
    }
    if region.kind.types() && !said.fixed {
        can.push(Action::ReplaceSelectedText);
    }
    if said.script.as_ref().is_some_and(|script| script.chooses) {
        can.push(Action::SetTextSelection);
    }
    can
}

/// Whether it is a number that can be put elsewhere.
fn moves(region: &Region) -> bool {
    let role = matches!(
        region.said.role,
        Some(Role::Slider | Role::SpinButton | Role::ScrollBar)
    );
    region.kind == Kind::Slider || role && region.said.number.is_some()
}

/// Names a row of a part's words.
pub fn row_id(part: Id, row: usize) -> NodeId {
    NodeId(id(part, ("words", row)))
}

/// The byte a place in the words of `part` is.
fn place(part: Id, script: &Script, at: TextPosition) -> Option<usize> {
    let row = (0..script.rows.len()).find(|&row| row_id(part, row) == at.node)?;
    Some(script.rows[row].byte(at.character_index))
}

impl State {
    pub fn ask(&mut self, request: ActionRequest) {
        self.asked.push_back(request);
    }

    /// Takes the next ask for this frame, if the page as it was heard can
    /// still answer it.
    pub fn take_ask(&mut self) {
        (self.asking, self.asked_choice) = (None, None);
        let Some(ask) = self.asked.pop_front() else {
            return;
        };
        self.again(Duration::ZERO);
        let front = Self::front_layer(self.last());
        let at = self.last().iter().find(|region| region.id == ask.target.0);
        let answers = |region: &&Region| {
            // What a sheet or a menu covers waits, but for what opened that.
            let covered = region.layer < front && region.said.open != Some(true);
            let sees = matches!(ask.action, Action::ScrollIntoView);
            actions(region).contains(&ask.action) && (sees || !covered)
        };
        let Some(region) = at.filter(answers) else {
            return;
        };
        let of = region.said.of;
        let (id, types) = (region.id, region.kind.types());
        let captures = matches!(region.kind, Kind::Capture | Kind::Cells);
        match ask.action {
            Action::Focus => {
                self.bring_focus(of.unwrap_or(id));
                self.asking = of.is_some().then_some(ask);
            }
            Action::Click if types => self.bring_focus(id),
            // A press on what takes everything gives it the keyboard as well.
            Action::Click if captures => {
                self.bring_focus(id);
                self.asking = Some(ask);
            }
            Action::Collapse if self.context.is_some_and(|(on, _)| on == id) => {
                self.context = None;
            }
            Action::SetTextSelection => {
                let selection = match (&ask.data, &region.said.script) {
                    (Some(ActionData::SetTextSelection(to)), Some(script)) => {
                        let anchor = place(id, script, to.anchor);
                        anchor.zip(place(id, script, to.focus))
                    }
                    _ => None,
                };
                self.asked_choice = selection.map(|(from, at)| (id, from, at));
            }
            _ => self.asking = Some(ask),
        }
    }

    fn take_asked(&mut self, id: Id, wanted: &[Action]) -> Option<ActionRequest> {
        let mine = |ask: &mut ActionRequest| ask.target.0 == id && wanted.contains(&ask.action);
        self.asking.take_if(mine)
    }

    /// Adds to what is done to a part what was asked of it.
    pub fn answer_ask(&mut self, id: Id, whole: Rect, response: &mut Response) {
        const PRESSES: [Action; 3] = [Action::Click, Action::Expand, Action::Collapse];
        if self.take_asked(id, &PRESSES).is_some() {
            self.forget_drag();
            response.click = Some(whole.center());
        }
        if self.take_asked(id, &[Action::ShowContextMenu]).is_some() {
            let corner = Point::new(whole.x, whole.bottom());
            response.other_click = Some(corner);
        }
        if self.take_asked(id, &[Action::ScrollIntoView]).is_some() {
            self.reveal = Some(whole);
        }
    }

    /// Whether a part was asked to have the keyboard, which another one has for
    /// it and has now: that is to go to this part.
    pub fn asked_to(&mut self, id: Id) -> bool {
        self.take_asked(id, &[Action::Focus]).is_some()
    }

    /// The number a part was asked to have outright.
    pub fn asked_value(&mut self, id: Id) -> Option<f64> {
        let ask = self.asking.as_ref().filter(|ask| ask.target.0 == id)?;
        match (ask.action, &ask.data) {
            (Action::SetValue, Some(ActionData::NumericValue(to))) if to.is_finite() => {
                let to = *to;
                self.asking = None;
                Some(to)
            }
            _ => None,
        }
    }

    /// The number a part was asked to have, `now` being the one it has.
    pub fn asked_number(&mut self, id: Id, now: f64, step: f64) -> Option<f64> {
        const MOVES: [Action; 3] = [Action::SetValue, Action::Increment, Action::Decrement];
        let ask = self.take_asked(id, &MOVES)?;
        let to = match (ask.action, ask.data) {
            (Action::Increment, _) => now + step,
            (Action::Decrement, _) => now - step,
            (_, Some(ActionData::NumericValue(to))) => to,
            (_, Some(ActionData::Value(words))) => words.trim().parse().ok()?,
            _ => return None,
        };
        to.is_finite().then_some(to)
    }

    /// The words a field was asked to take, and whether in place of all it has
    /// rather than of the chosen ones.
    pub fn asked_words(&mut self, id: Id) -> Option<(String, bool)> {
        let ask = self.take_asked(id, &[Action::SetValue, Action::ReplaceSelectedText])?;
        match ask.data {
            Some(ActionData::Value(words)) => Some((words.into(), ask.action == Action::SetValue)),
            _ => None,
        }
    }

    /// The words a part was asked to choose: from which byte to where the caret
    /// is to be, of what it shows.
    pub fn asked_selection(&mut self, id: Id) -> Option<(usize, usize)> {
        let (_, from, at) = self.asked_choice.take_if(|(on, ..)| *on == id)?;
        Some((from, at))
    }

    /// How many views to scroll by, across and down.
    pub fn asked_scroll(&mut self, id: Id) -> (f32, f32) {
        let ways = [
            (Action::ScrollLeft, (-1.0, 0.0)),
            (Action::ScrollRight, (1.0, 0.0)),
            (Action::ScrollUp, (0.0, -1.0)),
            (Action::ScrollDown, (0.0, 1.0)),
        ];
        let asked = |&(way, _): &(Action, _)| self.take_asked(id, &[way]).is_some();
        ways.into_iter()
            .find(asked)
            .map_or((0.0, 0.0), |(_, by)| by)
    }
}
