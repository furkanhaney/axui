//! The family's menu bar: File, View and Help as chips in the title bar.
//!
//! Atlas Studio has worn this bar since the fold, and the roof's other apps wore
//! nothing at all — a window's identity and its commands lived in whatever each
//! app happened to draw, or in the window manager's slab (owner, 2026-09-11:
//! "All apps should inherit the atlas studio context menu too, no? File, View,
//! Help. And consistent version." — and then: "It shouldn't be opt-ins. All apps
//! are mine. Let's force it."). So the bar is the RUNNER's, not the app's: every
//! app gets it by existing, and an app contributes items rather than drawing
//! chrome.
//!
//! The chip geometry is Studio's, verbatim and for its reasons (`menu_ui.rs`):
//! 8 pt of horizontal padding is `VSCode`'s `.menubar-menu-title`, and the row
//! must be told its own height because `MenuBar` sizes itself from
//! `interact_size.y` before any chip exists.

use crate::design::geometry::{Height, Pad, Radius};
use crate::design::typography::Token;
use egui::{Rect, Ui};

mod keyboard;

/// A menu chip and what drops out of it.
pub struct Menu<'a> {
    pub label: &'a str,
    pub items: Vec<Item<'a>>,
}

impl<'a> Menu<'a> {
    #[must_use]
    pub fn new(label: &'a str, items: Vec<Item<'a>>) -> Self {
        Self { label, items }
    }
}

/// One row of a dropped menu. `id` is what the app hears back; nothing else
/// travels, so an item is data and the handler is one `match`.
pub enum Item<'a> {
    Action {
        id: &'a str,
        label: &'a str,
        shortcut: Option<&'a str>,
        enabled: bool,
    },
    /// A checkable row. The tick is the state, not a second label.
    Toggle {
        id: &'a str,
        label: &'a str,
        on: bool,
    },
    Separator,
}

impl<'a> Item<'a> {
    #[must_use]
    pub const fn action(id: &'a str, label: &'a str) -> Self {
        Self::Action {
            id,
            label,
            shortcut: None,
            enabled: true,
        }
    }

    #[must_use]
    pub const fn keyed(id: &'a str, label: &'a str, shortcut: &'a str) -> Self {
        Self::Action {
            id,
            label,
            shortcut: Some(shortcut),
            enabled: true,
        }
    }

    #[must_use]
    pub const fn toggle(id: &'a str, label: &'a str, on: bool) -> Self {
        Self::Toggle { id, label, on }
    }
}

/// A menu chip's padding, rounding and row height — Studio's, so the two bars
/// are one bar.
const CHIP_PAD: egui::Vec2 = egui::vec2(Pad::Snug.pt() as f32, Pad::Tight.pt() as f32);
/// The chip's corner is the `Inset` tier: it is flat where it joins its dropped menu, so
/// it is never a capsule.
/// The gap between neighbouring chips; `width` predicts with the same number.
const CHIP_GAP: f32 = Pad::Tight.pt() as f32;
const CHIP_ROUNDING: u8 = Radius::Inset.pt() as u8;
/// Height of a titlebar menu row, including custom native menu content.
pub const CHIP_H: f32 = Height::Chip.pt();

/// Menus inherit host colors before egui constructs the popup frame.
pub fn popup_style(style: &mut egui::Style) {
    egui::containers::menu::menu_style(style);
    let p = crate::design::palette::current();
    style.override_font_id = Some(Token::Control.font_id());
    let v = &mut style.visuals;
    v.override_text_color = Some(p.fg);
    v.weak_text_color = Some(p.fg_dim);
    v.window_fill = p.well;
    // The open chip and its zero-gap popup form one surface. An outline across
    // their shared edge would divide them again.
    v.window_stroke = egui::Stroke::NONE;
    v.popup_shadow = egui::epaint::Shadow::NONE;
    v.menu_corner_radius = egui::CornerRadius {
        nw: 0,
        ne: 0,
        sw: CHIP_ROUNDING,
        se: CHIP_ROUNDING,
    };
    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = egui::Stroke::new(1.0, p.accent);
    for widget in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.bg_fill = p.panel;
        widget.weak_bg_fill = p.well;
        widget.bg_stroke = egui::Stroke::new(1.0, p.edge);
        widget.fg_stroke = egui::Stroke::new(1.0, p.accent);
    }
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, p.edge);
    v.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
    v.widgets.inactive.bg_stroke = egui::Stroke::NONE;
    for widget in [&mut v.widgets.hovered, &mut v.widgets.active] {
        widget.bg_fill = p.accent_soft;
        widget.weak_bg_fill = p.accent_soft;
        widget.fg_stroke = egui::Stroke::new(1.0, p.accent);
        widget.bg_stroke = egui::Stroke::NONE;
    }
    v.widgets.open.bg_fill = p.well;
    v.widgets.open.weak_bg_fill = p.well;
    v.widgets.open.bg_stroke = egui::Stroke::NONE;
}

pub(crate) fn popup_frame() -> egui::Frame {
    let mut style = egui::Style::default();
    popup_style(&mut style);
    egui::Frame::popup(&style)
}

fn attached_menu<R>(
    ui: &mut Ui,
    key: &str,
    button: egui::Button<'_>,
    keyboard_open: bool,
    content: impl FnOnce(&mut Ui) -> R,
) -> (egui::Response, Option<egui::InnerResponse<R>>) {
    let state_id = ui.id().with(("kit-menu-popup", key));
    let open = ui
        .data(|data| data.get_temp::<egui::Id>(state_id))
        .is_some_and(|id| egui::Popup::is_id_open(ui.ctx(), id));
    let button = if open {
        button
            .fill(crate::design::palette::current().well)
            .stroke(egui::Stroke::NONE)
            .corner_radius(egui::CornerRadius {
                nw: CHIP_ROUNDING,
                ne: CHIP_ROUNDING,
                sw: 0,
                se: 0,
            })
    } else {
        button
    };
    if keyboard_open {
        egui::Popup::open_id(ui.ctx(), ui.next_auto_id().with("popup"));
    }
    let result = egui::containers::menu::MenuButton::from_button(button).ui(ui, content);
    ui.data_mut(|data| data.insert_temp(state_id, egui::Popup::default_response_id(&result.0)));
    result
}

pub fn menu_bar_style(style: &mut egui::Style) {
    popup_style(style);
    style.spacing.button_padding = CHIP_PAD;
    // Butted together, "File View Help" reads as one run of prose rather than
    // three controls (owner, 2026-09-11: "too close to each other and have no
    // border at all, making them look like text"). The gap is what separates a
    // chip from its neighbour at rest, before any hover well appears.
    style.spacing.item_spacing.x = CHIP_GAP;
    style.spacing.interact_size.y = CHIP_H;
    for widget in [
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::same(CHIP_ROUNDING);
    }
    style.visuals.widgets.open.corner_radius = egui::CornerRadius {
        nw: CHIP_ROUNDING,
        ne: CHIP_ROUNDING,
        sw: 0,
        se: 0,
    };
}

/// The compact chip's width: one square of the chip's own height, in the chip's own
/// padding. Derived, so a change to either moves it.
const COMPACT_W: f32 = CHIP_H + 2.0 * CHIP_PAD.x;

/// How the chips fit the band they were handed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fit {
    /// Every chip, at its own width.
    Chips,
    /// One chip carrying all of them, because the three did not fit.
    Compact,
    /// Not even one chip fits. Nothing is drawn — a bar that overlaps the window
    /// controls is worse than a bar that is absent, and the app's menus are still
    /// reachable by right-click.
    Nothing,
}

const fn fit(natural: f32, available: f32) -> Fit {
    if natural <= available {
        Fit::Chips
    } else if COMPACT_W <= available {
        Fit::Compact
    } else {
        Fit::Nothing
    }
}

/// The room the chips will actually take inside a band `available` points wide — their
/// own width, the compact chip's, or none — so the title bar can lay out what follows
/// them from the same decision [`bar`] draws by.
///
/// Files and the Store both photographed the alternative at 420 points: `width` alone
/// says how wide three chips WANT to be, the bar drew them anyway, and File/View/Help ran
/// under the window controls with the resize glyph sitting on "Help".
#[must_use]
pub fn width_in(ui: &Ui, available: f32, menus: &[Menu<'_>]) -> f32 {
    if menus.is_empty() {
        return 0.0;
    }
    let natural = width(ui, menus);
    match fit(natural, available) {
        Fit::Chips => natural,
        Fit::Compact => COMPACT_W,
        Fit::Nothing => 0.0,
    }
}

/// Draw the chips inside `band` and report the id of whatever was chosen.
///
/// One resting ink for every chip label (Studio's rule: a bar whose left end
/// shouts and whose right end whispers reads as two bars), and hover is carried
/// by the chip behind the label.
///
/// The chips are CLAMPED to the band. A title bar's band ends where the window controls
/// begin, and a menu row that overflows it does not wrap or clip — it draws straight
/// through them, which is what a phone-width Files and Store were photographed doing.
/// Too narrow for three chips and they collapse into one ([`crate::design::icons::Icon::More`], named for a
/// screen reader, every menu inside it as a submenu); too narrow for even that and the
/// bar draws nothing rather than something illegible.
pub fn bar(ui: &mut Ui, band: Rect, menus: &[Menu<'_>]) -> Option<String> {
    if menus.is_empty() || band.width() <= 0.0 {
        return None;
    }
    let palette = crate::design::palette::current();
    let natural = width(ui, menus);
    let fit = fit(natural, band.width());
    let keyboard_id = ui.id().with(("kit-menu-keyboard", ui.ctx().viewport_id()));
    let mut keyboard = ui
        .data(|data| data.get_temp::<keyboard::Keyboard>(keyboard_id))
        .unwrap_or_default();
    let mut chosen = keyboard.begin(ui.ctx(), menus, fit);
    let row_rect = Rect::from_center_size(
        band.center(),
        egui::vec2(band.width(), CHIP_H.min(band.height())),
    );
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(row_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    menu_bar_style(row.style_mut());
    match fit {
        Fit::Nothing => {}
        Fit::Chips => {
            egui::MenuBar::new()
                .style(menu_bar_style)
                .config(egui::containers::menu::MenuConfig::new().style(popup_style))
                .ui(&mut row, |ui| {
                    for (index, menu) in menus.iter().enumerate() {
                        let label = Token::Control
                            .rich(menu.label, palette)
                            .color(palette.fg_dim);
                        let selected = keyboard.active && keyboard.menu == index;
                        let (response, _) = attached_menu(
                            ui,
                            menu.label,
                            egui::Button::new(label),
                            selected && keyboard.open,
                            |ui| {
                                keyboard_rows(
                                    ui,
                                    &menu.items,
                                    &mut chosen,
                                    selected.then_some(&keyboard),
                                );
                            },
                        );
                        if selected {
                            keyboard.attached(&response);
                            keyboard.focus(&response, keyboard.row.is_none());
                        }
                    }
                });
        }
        Fit::Compact => {
            egui::MenuBar::new()
                .style(menu_bar_style)
                .config(egui::containers::menu::MenuConfig::new().style(popup_style))
                .ui(&mut row, |ui| {
                    let (resp, _) = attached_menu(
                        ui,
                        "compact",
                        egui::Button::new("").min_size(egui::vec2(CHIP_H, CHIP_H)),
                        keyboard.active && keyboard.open,
                        |ui| {
                            ui.set_min_width(200.0);
                            for (index, menu) in menus.iter().enumerate() {
                                let label = Token::Control
                                    .rich(menu.label, palette)
                                    .color(palette.fg_dim);
                                // inside a menu, `menu_button` is a SUBMENU button: the
                                // three menus keep their own rows and their own ids.
                                let selected = keyboard.active && keyboard.menu == index;
                                if keyboard.active {
                                    let submenu =
                                        egui::containers::menu::SubMenu::id_from_widget_id(
                                            ui.next_auto_id(),
                                        );
                                    if selected && keyboard.nested {
                                        egui::containers::menu::MenuState::mark_shown(
                                            ui.ctx(),
                                            submenu,
                                        );
                                    }
                                    egui::containers::menu::MenuState::from_ui(ui, |state, _| {
                                        if selected {
                                            state.open_item = keyboard.nested.then_some(submenu);
                                        }
                                    });
                                }
                                let (response, _) = egui::containers::menu::SubMenuButton::new(
                                    label,
                                )
                                .ui(ui, |ui| {
                                    keyboard_rows(
                                        ui,
                                        &menu.items,
                                        &mut chosen,
                                        (selected && keyboard.nested).then_some(&keyboard),
                                    );
                                });
                                keyboard.focus(&response, selected && !keyboard.nested);
                            }
                        },
                    );
                    if keyboard.active {
                        keyboard.attached(&resp);
                    }
                    crate::design::icons::draw_icon(
                        ui.painter(),
                        Rect::from_center_size(resp.rect.center(), egui::Vec2::splat(CHIP_H * 0.7)),
                        crate::design::icons::Icon::More,
                        palette.fg_dim,
                    );
                    // The button carries no text, so egui has nothing to name it by; the
                    // name is announced and never painted, as the window controls are.
                    crate::components::a11y_label(
                        &resp,
                        crate::text::strings::word(crate::text::strings::Word::More),
                    );
                });
        }
    }
    if keyboard.active && chosen.is_some() {
        keyboard.finish(ui.ctx());
    }
    ui.data_mut(|data| data.insert_temp(keyboard_id, keyboard));
    chosen
}

/// One dropped menu's rows, wherever they are dropped: under a chip, under the compact
/// chip's submenu, or under a right-click ([`context`]). Written once because three
/// copies of a `match` over [`Item`] is three places for a row kind to go missing.
fn rows(ui: &mut Ui, items: &[Item<'_>], chosen: &mut Option<String>) {
    keyboard_rows(ui, items, chosen, None);
}

fn keyboard_rows(
    ui: &mut Ui,
    items: &[Item<'_>],
    chosen: &mut Option<String>,
    keyboard: Option<&keyboard::Keyboard>,
) {
    ui.set_min_width(200.0);
    ui.style_mut().override_font_id = Some(Token::Control.font_id());
    for (index, item) in items.iter().enumerate() {
        match item {
            Item::Separator => {
                ui.separator();
            }
            Item::Action {
                id,
                label,
                shortcut,
                enabled,
            } => {
                let button = egui::Button::new(*label).shortcut_text(shortcut.unwrap_or_default());
                // `Item::Action` carries only a flag, no reason, so `gate` (which owes the
                // user one) cannot apply; a menu row that is off is genuinely inert.
                let response = ui.add_enabled(*enabled, button);
                // Heard as its label, with its keys beside it and not in it.
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, *enabled, *label)
                });
                #[cfg(feature = "accesskit")]
                if let Some(keys) = shortcut {
                    ui.ctx().accesskit_node_builder(response.id, |node| {
                        node.set_keyboard_shortcut(*keys);
                    });
                }
                if let Some(keyboard) = keyboard {
                    keyboard.focus(&response, keyboard.row == Some(index) && *enabled);
                }
                if response.clicked() {
                    *chosen = Some((*id).to_owned());
                    ui.close();
                }
            }
            Item::Toggle { id, label, on } => {
                let mut checked = *on;
                let response = ui
                    .scope(|ui| {
                        ui.visuals_mut().widgets.inactive.bg_stroke =
                            egui::Stroke::new(1.0, crate::design::palette::current().edge);
                        ui.checkbox(&mut checked, *label)
                    })
                    .inner;
                if let Some(keyboard) = keyboard {
                    keyboard.focus(&response, keyboard.row == Some(index));
                }
                if response.clicked() {
                    *chosen = Some((*id).to_owned());
                    ui.close();
                }
            }
        }
    }
}

/// The right-click menu, from the same data as the bar's.
///
/// A Notepad is mostly its context menus (owner, 2026-09-11: "A lot of
/// Notepad/text lives in context menus, which should live in kit"), and an app
/// that writes its own writes the family's menu slightly differently — so the
/// rows, the chip style and the ids are the kit's here too. Hang it on the
/// response of whatever was clicked:
///
/// ```ignore
/// if let Some(id) = menu::context(&response, &menu::text_editing(has_selection)) {
///     match id.as_str() { "kit.text.copy" => ..., _ => {} }
/// }
/// ```
#[must_use]
pub fn context(response: &egui::Response, items: &[Item<'_>]) -> Option<String> {
    let mut chosen = None;
    egui::Popup::context_menu(response)
        .style(popup_style)
        .frame(popup_frame())
        .show(|ui| rows(ui, items, &mut chosen));
    chosen
}

/// The rows every text surface has, in the order every text surface has had
/// them since Windows 3.1 — undo, a rule, the clipboard three, a rule, select
/// all. `selection` greys the three that need one; `clipboard` greys Paste when
/// there is nothing to paste.
#[must_use]
pub fn text_editing(selection: bool, clipboard: bool) -> Vec<Item<'static>> {
    let gated = |id, label, shortcut, on| Item::Action {
        id,
        label,
        shortcut: Some(shortcut),
        enabled: on,
    };
    use crate::text::strings::{word, Word};
    vec![
        gated("kit.text.undo", word(Word::Undo), "Ctrl+Z", true),
        Item::Separator,
        gated("kit.text.cut", word(Word::Cut), "Ctrl+X", selection),
        gated("kit.text.copy", word(Word::Copy), "Ctrl+C", selection),
        gated("kit.text.paste", word(Word::Paste), "Ctrl+V", clipboard),
        gated("kit.text.delete", word(Word::Delete), "Del", selection),
        Item::Separator,
        gated("kit.text.select_all", word(Word::SelectAll), "Ctrl+A", true),
    ]
}

/// One page tab in the title bar: the pages an app is made of, as the segmented
/// tabs every kit dashboard already uses. Files had Settings and Plugins there
/// before the bar became the runner's; the Store has its categories. A tab is a
/// PLACE (you are on it), where a menu row is an ACTION — which is why these are
/// not View rows.
pub struct Tab<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub selected: bool,
}

impl<'a> Tab<'a> {
    #[must_use]
    pub const fn new(id: &'a str, label: &'a str, selected: bool) -> Self {
        Self {
            id,
            label,
            selected,
        }
    }
}

/// The gap between segments. A tab already carries its own border; a border
/// drawn around bordered things is a border twice (owner, 2026-09-11, on the
/// track this used to draw: "you added to the MOLE, MOLE, MOLE that is the
/// utilities and it looks even stupider than before").
const TAB_SPACING: f32 = 4.0;

/// Draw the tabs inside `band`, left to right, and report the one that was
/// clicked. Nothing is drawn for an empty list.
pub fn tabs(ui: &mut Ui, band: Rect, tabs: &[Tab<'_>]) -> Option<String> {
    if tabs.is_empty() || band.width() <= 0.0 {
        return None;
    }
    let mut chosen = None;
    // The segments share ONE track. Without it four segmented tabs floating in
    // a title bar read as four buttons, which is what they were called (owner,
    // 2026-09-11: "Those 4 buttons were supposed to be tabs like Atlas") — in
    // Atlas the same shape sits inside a dashboard row, where the surrounding
    // panel does this job. A title bar has no such panel, so the track has to
    // come with the tabs.
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(band)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.spacing_mut().item_spacing.x = TAB_SPACING;
    for tab in tabs {
        if crate::components::segmented_tab(&mut row, tab.label, tab.selected) {
            chosen = Some(tab.id.to_owned());
        }
    }
    chosen
}

#[cfg(test)]
#[path = "tests.rs"]
mod menu_tests;

/// How much room the chips take, so a caller can lay something out after them.
/// Measured the way they are drawn: each label at `Token::Control` inside its
/// own padding, with the chips butted together.
#[must_use]
pub fn width(ui: &Ui, menus: &[Menu<'_>]) -> f32 {
    menus
        .iter()
        .map(|menu| {
            Token::Control
                .layout_no_wrap(
                    ui.painter(),
                    menu.label,
                    crate::design::palette::current().fg_dim,
                )
                .size()
                .x
                + 2.0 * CHIP_PAD.x
        })
        .sum::<f32>()
        + menus.len().saturating_sub(1) as f32 * CHIP_GAP
}
