/// A sidebar navigation row: neutral marker + brighter label when selected, animated
/// quiet fill on hover.
pub fn nav_item(ui: &mut egui::Ui, label: &str, selected: bool, indent: f32) -> bool {
    nav_item_icon(ui, label, None, selected, indent)
}

/// [`nav_item`] with an optional leading icon. Hover eases fill AND foreground together
/// (`hover_t`), so a row brightens as one piece instead of the wash appearing under
/// unchanged grey text; the icon rides the same ramp a step dimmer, and flips to the
/// foreground ink on the selected row to echo the selection marker.
pub fn nav_item_icon(
    ui: &mut egui::Ui,
    label: &str,
    icon: Option<crate::design::icons::Icon>,
    selected: bool,
    indent: f32,
) -> bool {
    nav_item_icon_collapsible(ui, label, icon, selected, indent, false)
}

/// [`nav_item_icon`] with a COLLAPSED mode: icon only, centred, the label demoted to the
/// hover tooltip (it stays the accessible name either way). One function rather than a
/// second bespoke row so the collapsed rail cannot drift from the expanded list.
pub fn nav_item_icon_collapsible(
    ui: &mut egui::Ui,
    label: &str,
    icon: Option<crate::design::icons::Icon>,
    selected: bool,
    indent: f32,
    collapsed: bool,
) -> bool {
    nav_item_icon_collapsible_response(ui, label, icon, selected, indent, collapsed).clicked()
}

/// A navigation row's label size relative to the body text.
pub const NAV_LABEL_SCALE: f32 = 1.10;
/// Navigation rows are one contiguous sequence. Kept as a public zero for the application
/// shells that still call `add_space(NAV_ROW_GAP)` after each row.
pub const NAV_ROW_GAP: f32 = 0.0;

const NAV_ROW_HEIGHT: f32 = crate::design::geometry::Height::Row.pt();
const NAV_CONTENT_INSET: f32 = 10.0;

/// [`nav_item_icon_collapsible`] returning the full [`Response`](egui::Response) rather
/// than a click flag, for callers that need hover, context menus, or drag state (an app
/// shell can warm a destination's data on hover, before the click).
///
/// Neutralizes egui's inter-widget gap for its own allocation, so consecutive rows share an
/// exact edge and the selected row can own that edge instead of floating between two
/// unrelated separators. A navigation sequence is one piece of chrome, not a stack of
/// widgets that happen to be adjacent.
pub fn nav_item_icon_collapsible_response(
    ui: &mut egui::Ui,
    label: &str,
    icon: Option<crate::design::icons::Icon>,
    selected: bool,
    indent: f32,
    collapsed: bool,
) -> egui::Response {
    #[cfg(debug_assertions)]
    if let Some(icon) = icon {
        assert_distinct_nav_icon(ui, icon, label);
    }
    row(
        ui,
        label,
        icon,
        selected,
        indent,
        if collapsed {
            RowKind::CollapsedNav
        } else {
            RowKind::Nav
        },
    )
}

/// The same row, for a sequence of LIKE things: a document tree, a folder's
/// children, a list of search hits. There one icon per KIND is the information
/// and repeating it is right — forty documents in a vault are forty documents.
///
/// The distinct-icon ledger on [`nav_item_icon`] is a rule about a RAIL of
/// PLACES, where a repeated glyph means the rail distinguishes nothing (owner,
/// 2026-08-31). A tree is not that, and until this existed an app had two bad
/// options: crash on its own content, or hand-roll a row and copy this chrome
/// into a sibling. Files took the second and Reader found the first, which is
/// two apps inventing around one gap — the kit's own climb trigger
/// (rasat/docs/cycle.md).
///
/// Identical paint, identical metrics, no ledger. Reach for [`nav_item_icon`]
/// when the icons are meant to tell the rows apart, and for this when they are
/// meant to say what kind of thing the row is.
pub fn list_item_icon(
    ui: &mut egui::Ui,
    label: &str,
    icon: Option<crate::design::icons::Icon>,
    selected: bool,
    indent: f32,
) -> egui::Response {
    row(ui, label, icon, selected, indent, RowKind::List)
}

#[derive(Clone, Copy)]
enum RowKind {
    Nav,
    CollapsedNav,
    List,
}

/// The shared body of both. Private: the choice a caller makes is what KIND of
/// sequence this is, and the two public names above are that choice.
fn row(
    ui: &mut egui::Ui,
    label: &str,
    icon: Option<crate::design::icons::Icon>,
    selected: bool,
    indent: f32,
    kind: RowKind,
) -> egui::Response {
    let w = ui.available_width();
    // A navigation sequence is one piece of chrome. Neutralize egui's implicit inter-widget
    // gap for this allocation so consecutive rows share an exact edge; the active row can
    // then own that edge instead of floating between unrelated separators.
    let item_spacing_y = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, NAV_ROW_HEIGHT), Sense::click());
    ui.spacing_mut().item_spacing.y = item_spacing_y;
    // The panel frame pads content, not selection. Keep the allocated content
    // rectangle for text/icons but let navigation own the complete rail slot.
    let mut slot = rect;
    if !matches!(kind, RowKind::List) {
        if let Some(panel) = ui.stack().iter().find(|node| {
            matches!(
                node.kind(),
                Some(egui::UiKind::LeftPanel | egui::UiKind::RightPanel)
            )
        }) {
            slot.min.x = panel.max_rect.left().max(ui.clip_rect().left());
            slot.max.x = panel.max_rect.right().min(ui.clip_rect().right());
        }
    }
    let resp = ui.interact(slot, resp.id, Sense::click());
    let t = hover_t(ui, &resp);
    let pal = crate::design::palette::current();
    let p = ui.painter();
    let fill = if selected {
        pal.panel
    } else {
        pal.panel.gamma_multiply(t)
    };
    p.rect_filled(slot, 0.0, fill);
    // Inactive rows contribute only their trailing separator. The active row replaces that
    // loose line with one complete border around the exact same slot, so fill, edge and hit
    // target cannot drift into three almost-aligned geometries.
    let divider_strength = if selected { 0.42 } else { 0.16 + 0.42 * t };
    let divider = Stroke::new(
        1.0,
        pal.fg_faint.gamma_multiply(divider_strength),
    );
    if selected {
        p.rect_stroke(slot, 0.0, divider, egui::StrokeKind::Inside);
    } else {
        p.line_segment(
            [
                Pos2::new(slot.left(), slot.bottom() - 0.5),
                Pos2::new(slot.right(), slot.bottom() - 0.5),
            ],
            divider,
        );
    }
    crate::components::focus_ring(p, &resp, 0.0);
    let fg = if selected {
        pal.fg
    } else {
        lerp_color(
            pal.fg_faint,
            pal.fg_dim,
            t,
        )
    };
    // `indent` may add hierarchy, but every product gets enough fixed leading room for the
    // icon. Rasat intentionally passes zero here; without this floor the icon started on the
    // row edge and its first stroke was clipped by the old selection marker.
    let content_inset = indent.max(NAV_CONTENT_INSET);
    let mut x = rect.left() + content_inset;
    if matches!(kind, RowKind::CollapsedNav) {
        if let Some(icon) = icon {
            const ICON_SIZE: f32 = 16.0;
            let icon_color = if selected {
                pal.fg
            } else {
                lerp_color(
                    pal.fg_faint,
                    pal.fg_dim,
                    t,
                )
            };
            crate::design::icons::draw_icon(
                p,
                Rect::from_center_size(rect.center(), Vec2::splat(ICON_SIZE)),
                icon,
                icon_color,
            );
        }
        a11y_toggle(&resp, label, selected);
        return crate::components::tooltip(resp, label);
    }
    if let Some(icon) = icon {
        const ICON_SIZE: f32 = 16.0;
        const ICON_GAP: f32 = 10.0;
        let icon_color = if selected {
            pal.fg
        } else {
            lerp_color(
                pal.fg_faint,
                pal.fg_dim,
                t,
            )
        };
        crate::design::icons::draw_icon(
            p,
            Rect::from_center_size(
                Pos2::new(x + ICON_SIZE / 2.0, rect.center().y),
                Vec2::splat(ICON_SIZE),
            ),
            icon,
            icon_color,
        );
        x += ICON_SIZE + ICON_GAP;
    }
    // The rail is a fixed-width column; a label with no fitting at all overflows past
    // `rect.right()` and gets hard-clipped by the panel edge (owner crop, Spanish "Conjuntos
    // de datos" cut mid-word to "Conjuntos de da"). `ellipsize` measures at the token's base
    // scale, so the available width is converted back out of `NAV_LABEL_SCALE` before the
    // search and the fitted string is painted back at the same scale — the two stay in sync
    // without `ellipsize` needing a scale parameter of its own.
    let available = (rect.right() - NAV_CONTENT_INSET - x).max(0.0);
    let (shown, cut) = ellipsize(p, Token::Control, label, available / NAV_LABEL_SCALE);
    Token::Control.paint_scaled(
        p,
        Pos2::new(x, rect.center().y),
        Align2::LEFT_CENTER,
        shown,
        fg,
        NAV_LABEL_SCALE,
    );
    a11y_toggle(&resp, label, selected);
    if cut {
        crate::components::tooltip(resp, label)
    } else {
        resp
    }
}

/// Every `a11y_*` helper reports the control as enabled or not from the response
/// (`ui.add_enabled_ui(false, …)` reaches assistive tech, not only the paint).
///
/// Register an accessible label + role for a hand-painted click-target. Atlas paints its own
/// widget text via `painter.text(..)`, so egui never learns the label from a `Button`/`Label`
/// widget — without telling it here, the control is an unnamed click box to a screen reader
/// (and to `egui_kittest`'s `get_by_label`). Metadata only: changes nothing painted, adds no
/// focus behaviour; it just names the control in the accessibility tree. This is THE one hook
/// every bespoke `Sense::click()` region across the UI should call, so a11y lives in one place
/// exactly like the visual kit does. Use [`a11y_toggle`] instead when the control has an
/// on/off/selected state (nav rows, tool/type pickers, layer visibility eyes).
pub fn a11y_label(resp: &egui::Response, label: &str) {
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, resp.enabled(), label));
}

/// Says that `ui` is a dialog the page waits on, and what it is called.
#[cfg_attr(not(feature = "accesskit"), allow(unused_variables))]
#[cfg(feature = "app")]
pub(crate) fn a11y_dialog(ui: &egui::Ui, name: Option<&str>) {
    #[cfg(feature = "accesskit")]
    ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
        node.set_role(egui::accesskit::Role::Dialog);
        node.set_modal();
        if let Some(name) = name {
            node.set_label(name);
        }
    });
}

/// Like [`a11y_label`] but for a toggle/selectable control, carrying its selected state so a
/// screen reader announces "selected"/"not selected".
pub fn a11y_toggle(resp: &egui::Response, label: &str, selected: bool) {
    resp.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            resp.enabled(),
            selected,
            label,
        )
    });
}

/// Like [`a11y_toggle`] but with CHECKBOX semantics: a settings switch whose on/off state is
/// the control's meaning (not a selected-row-in-a-set, which is what `SelectableLabel` says).
/// A screen reader announces "`<label>`, checkbox, checked/unchecked", and the distinct role
/// lets the a11y tree (and kittest) tell a plugin's switch row from a nav row that happens
/// to share its name ("Scenes" the sidebar tab vs "Scenes" the plugin).
pub fn a11y_switch(resp: &egui::Response, label: &str, on: bool) {
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, resp.enabled(), on, label));
}

/// Name a DROPDOWN for assistive tech, keeping combo semantics.
///
/// `egui::ComboBox` exposes its selected text but no NAME — a screen reader announces the
/// current pick with no idea what the picker chooses, and the a11y sweep gate
/// (`kittest_every_interactive_node_is_named`) rejects it. Pass the stable purpose
/// ("Seed mode", "Active entity"); the current value is already painted and announced.
pub fn a11y_combo(resp: &egui::Response, label: &str) {
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, resp.enabled(), label));
}

/// Name a TEXT FIELD for assistive tech and expose its programmatic setter.
///
/// A bare `TextEdit` reports its CONTENTS but not what it is for, so a screen reader announces
/// an empty box with no idea what belongs in it — the hint text is painted, not exposed. The
/// standing rule is that every interactive widget carries a name; a field the user must type
/// into is the least excusable one to leave anonymous.
pub fn a11y_text_field(
    ui: &mut egui::Ui,
    resp: &mut egui::Response,
    label: &str,
    value: &mut String,
) {
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, resp.enabled(), label));
    #[cfg(not(feature = "accesskit"))]
    let _ = (ui, value);
    #[cfg(feature = "accesskit")]
    {
        use egui::accesskit::{Action, ActionData};
        let replacement = ui.input(|input| {
            input
                .accesskit_action_requests(resp.id, Action::SetValue)
                .find_map(|request| match &request.data {
                    Some(ActionData::Value(value)) => Some(value.clone()),
                    _ => None,
                })
        });
        if let Some(replacement) = replacement {
            *value = replacement.into();
            resp.mark_changed();
        }
        ui.ctx().accesskit_node_builder(resp.id, |node| {
            node.add_action(Action::SetValue);
        });
    }
}

/// Name a DISCLOSURE (a fold header) and report whether it is expanded, so a screen
/// reader says "Layers, expanded" instead of calling an open section "selected".
pub fn a11y_disclosure(resp: &egui::Response, label: &str, expanded: bool) {
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::CollapsingHeader, resp.enabled(), label)
    });
    #[cfg(feature = "accesskit")]
    resp.ctx
        .accesskit_node_builder(resp.id, |node| node.set_expanded(expanded));
    #[cfg(not(feature = "accesskit"))]
    let _ = expanded;
}

/// Like [`a11y_label`] but for a hand-painted scrub/seek control, carrying its current value
/// so a screen reader announces "Timeline, slider, 3" rather than an unnamed click box —
/// and so `egui_kittest` can read the position back (`Role::Slider` + numeric value in the
/// accessibility tree). Metadata only, exactly like its two siblings.
pub fn a11y_slider(resp: &egui::Response, label: &str, value: f64) {
    resp.widget_info(|| egui::WidgetInfo::slider(resp.enabled(), value, label));
}

/// Attach hover help to a control — THE one hook for tooltips, for the same reason
/// [`a11y_label`] is the one hook for names. Before this existed the "skip an empty string"
/// decision was written out three times in three files, which is how the fourth control
/// ships with no tooltip at all: a rule re-implemented per call site is a rule that most
/// call sites forget.
///
/// There is deliberately no way to express "no tooltip" here. The three implementations this
/// replaced each treated `""` as "attach nothing", which is how a sentinel becomes a policy:
/// an empty string is indistinguishable from a runtime value that came back empty by mistake,
/// so the silent case and the bug case look identical six months later. A control that
/// genuinely needs no hover help does not call this function; one that needs it passes real
/// text. `tooltips defeated by an empty literal` holds that line at zero.
///
/// Hover help is NOT owed by every control — a button labelled "Save" explains itself, and a
/// tooltip repeating a visible word is noise. It is owed where the control is icon-only or
/// ambiguous, and above all where the control is refusing: see [`gate`].
pub fn tooltip(resp: egui::Response, text: &str) -> egui::Response {
    resp.on_hover_text(text)
}

/// Why a control the user can SEE cannot act right now, and what would lift the block.
///
/// Build one only where the action is CONCEPTUALLY RELEVANT to what is on screen but is
/// currently refused. An action that makes no sense for this object is not blocked, it is
/// inapplicable, and an inapplicable action is not rendered at all — a row of grey controls
/// that could never apply teaches the user to ignore grey. See `docs/ui/availability.md`.
#[derive(Clone, Copy)]
pub struct Blocked<'a> {
    /// Why it is refused, in the user's terms: "This project is read-only".
    pub reason: &'a str,
    /// The step that would lift the block: "Make a local copy first". `None` ONLY when no
    /// user action can lift it — and a control the user can never unblock is usually a
    /// control that should not be on screen.
    pub remediation: Option<&'a str>,
}

/// What a control may do right now. Two RENDERED states — the third, inapplicable, is the
/// absence of the control.
pub enum Availability<'a> {
    /// The user can do this.
    Available,
    /// The user cannot do this yet, and this is why.
    Blocked(Blocked<'a>),
}

/// The availability gate: THE one hook that decides whether a control may act, and the only
/// way to read the click of one that may not.
///
/// Atlas deliberately does NOT use egui's native disabled state for a blocked action. A
/// widget rendered under `add_enabled(false, …)` is dropped from focus registration outright
/// — `interested_in_focus = w.enabled && …` in egui's `context.rs` — so a keyboard user
/// cannot reach it, cannot hover it, and is told nothing whatsoever, while a pointer user at
/// least gets `on_disabled_hover_text`. Greying a control out is the exact moment the UI owes
/// the user MORE information, so the state that hands them least is the wrong mechanism.
///
/// A blocked control here therefore stays a REAL control — enabled, focusable, hoverable,
/// clickable. It merely refuses, and says why. Disabling is a precision tool: it needs the
/// same justification a confirm dialog needs, which is why the reason is not optional.
///
/// The user-facing explanation for a blocked control: the reason, then the remediation as its
/// own paragraph. Separate from [`gate`] so the wording contract is pinned by a test rather
/// than by reading a `format!` inside a painting function.
pub fn blocked_help(blocked: &Blocked<'_>) -> String {
    match blocked.remediation {
        Some(next) => format!("{}\n\n{next}", blocked.reason),
        None => blocked.reason.to_owned(),
    }
}

/// `name` is the control's own accessible name ("Export"). It is re-announced here because a
/// blocked control's name and its reason have to arrive together: a screen-reader user cannot
/// see the scrim, so "Export" alone tells them nothing has changed.
///
/// Returns whether the action may run — always false while blocked, so a caller cannot wire
/// a blocked control to its action by accident. A silent no-op is the failure this hook
/// exists to delete.
pub fn gate(
    ui: &mut egui::Ui,
    resp: &egui::Response,
    name: &str,
    state: &Availability<'_>,
) -> bool {
    gate_widget(ui, resp, name, state, egui::WidgetType::Button)
}

/// Gate a control while retaining its semantic role (for example, a `ComboBox`).
/// Like [`gate`], this reports availability without removing keyboard focus,
/// and callers must run the action or open the popup only when it returns true.
pub fn gate_widget(
    ui: &mut egui::Ui,
    resp: &egui::Response,
    name: &str,
    state: &Availability<'_>,
    kind: egui::WidgetType,
) -> bool {
    let Availability::Blocked(blocked) = state else {
        return resp.clicked();
    };
    let help = blocked_help(blocked);

    // The accessibility semantics are the one layer that must NOT be faked. egui derives the
    // AccessKit node's disabled flag from `WidgetInfo::enabled` (`if !info.enabled {
    // builder.set_disabled() }`), which is independent of `Ui::is_enabled` — so the node
    // reports unavailable while the widget stays focusable. That combination is exactly
    // aria-disabled, and it is why this fake is worth having: recognisable as a button,
    // reachable by Tab, announced as disabled.
    //
    // The NAME stays the control's own. An earlier draft appended the reason to it, which
    // delivered the information and broke every label lookup in the app — and re-announced a
    // paragraph every time focus landed. The reason belongs in the node's DESCRIPTION, which
    // is a channel egui never uses: nothing in egui 0.33 calls `set_description`, so a
    // tooltip is invisible to a screen reader. Hence the direct builder write.
    resp.widget_info(|| egui::WidgetInfo::labeled(kind, false, name));
    #[cfg(feature = "accesskit")]
    ui.ctx().accesskit_node_builder(resp.id, |node| {
        node.set_description(help.clone());
    });

    // Dim after the fact rather than at paint time: one scrim covers every hand-painted
    // control in the kit, so "unavailable" cannot come to look different in six surfaces.
    let pal = crate::design::palette::current();
    let p = ui.painter();
    // Radius follows the pill class so the scrim hugs the control it dims.
    p.rect_filled(
        resp.rect,
        resp.rect.height() / 2.0,
        pal.bg.gamma_multiply(0.55),
    );

    // Refusal must not look like success. The control underneath already painted its own
    // pressed/hover state before we got here, and a scrim alone would leave an activated
    // blocked button reading as an activated button — trading silent failure for misleading
    // acknowledgement. A danger-toned ring on the refusing frame says "heard, and no".
    if resp.is_pointer_button_down_on() || resp.clicked() {
        p.rect_stroke(
            resp.rect,
            8.0,
            Stroke::new(1.4, pal.danger.gamma_multiply(0.85)),
            egui::StrokeKind::Middle,
        );
    }

    // Pointer and keyboard both reach the explanation. Hover is the pointer's channel;
    // activation and focus force it open so a keyboard user is never left guessing why
    // nothing happened. Reasons are borrowed per frame from live state, never cached, so
    // what is on screen cannot outlive the condition that produced it.
    // A click puts hover tips away, so a refused one takes the focus and the reason
    // stays until the person goes on.
    if resp.clicked() {
        resp.request_focus();
    }
    if resp.clicked() || resp.has_focus() {
        show_reason(ui, resp, &help);
        return false;
    }
    crate::components::tooltip(resp.clone(), &help);
    false
}

/// The reason under a refusing control, or over it at the page's end. It is only painted:
/// egui gives any floating area the clicks meant for what it covers, such as the button
/// below this one.
fn show_reason(ui: &egui::Ui, resp: &egui::Response, help: &str) {
    const APART: f32 = 4.0;
    let pal = crate::design::palette::current();
    let layer = egui::LayerId::new(egui::Order::Tooltip, resp.id.with("reason"));
    let painter = ui.ctx().layer_painter(layer);
    let format = Token::Body.text_format_with_color(pal.fg);
    let widest = ui.spacing().tooltip_width;
    let galley = painter.layout_job(egui::text::LayoutJob {
        wrap: egui::text::TextWrapping::wrap_at_width(widest),
        ..egui::text::LayoutJob::single_section(help.to_owned(), format)
    });
    let pad = Vec2::splat(f32::from(crate::design::geometry::Pad::Tight.pt()));
    let size = galley.size() + 2.0 * pad;
    let page = ui.ctx().content_rect();
    let below = resp.rect.bottom() + APART;
    let top = if below + size.y > page.bottom() {
        resp.rect.top() - APART - size.y
    } else {
        below
    };
    let left = resp.rect.left().min(page.right() - size.x).max(page.left());
    let rect = Rect::from_min_size(egui::pos2(left, top), size);
    let radius = crate::design::geometry::Radius::Inset.pt();
    painter.rect(
        rect,
        radius,
        pal.well,
        Stroke::new(1.0, pal.edge),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.min + pad, galley, pal.fg);
}

/// The primary action button: accent-soft pill warming toward the accent on hover.
/// What the one dialog footer reported.
pub struct DialogFooter {
    pub primary_clicked: bool,
    pub secondary_clicked: bool,
}

/// The one action footer: a right-aligned [secondary · primary] pair whose widths are
/// DERIVED from their labels, sharing `button_primary`/`button_secondary`'s one 40-point
/// capsule geometry. Every Save/Cancel or Save/Revert surface composes this
/// inside the same container as its content, so cross-surface drift in size, spacing,
/// or alignment is unrepresentable — the 2026-08-17 Settings crops came from two
/// surfaces hand-rolling this row with hand-picked widths.
pub fn dialog_footer(
    ui: &mut egui::Ui,
    secondary: crate::components::labels::Secondary<'_>,
    primary: crate::components::labels::Primary<'_>,
) -> DialogFooter {
    let (secondary, primary) = (secondary.0, primary.0);
    let derive_w = |ui: &egui::Ui, label: &str| {
        let text = Token::Control
            .layout_no_wrap(ui.painter(), label, Color32::WHITE)
            .size()
            .x;
        (text + 44.0).max(96.0)
    };
    let mut out = DialogFooter {
        primary_clicked: false,
        secondary_clicked: false,
    };
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), crate::design::geometry::Height::Button.pt()),
        egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let pw = derive_w(ui, primary);
        if button_primary(ui, pw, primary).clicked() {
            out.primary_clicked = true;
        }
        ui.add_space(8.0);
        let sw = derive_w(ui, secondary);
        if button_secondary(ui, sw, secondary).clicked() {
            out.secondary_clicked = true;
        }
    });
    out
}

/// The affirmative button: a fully-round accent-outlined capsule, 40pt tall, `w` wide.
///
/// Its fill is a soft accent wash that warms on hover; the ring stays at full accent so the
/// shape holds at a glance even against a busy surface. The visible label is also the
/// accessible name, so it must read as an action on its own — "Publish", not "OK".
///
/// Pair with [`button_secondary`] for the dismissing side, and prefer
/// [`dialog_footer`] where both appear together: it owns the order, which differs by
/// platform and is not a call site's decision.
pub fn button_primary(ui: &mut egui::Ui, w: f32, label: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, crate::design::geometry::Height::Button.pt()), Sense::click());
    let t = hover_t(ui, &resp);
    let pal = crate::design::palette::current();
    let p = ui.painter();
    let fill = lerp_color(
        pal.accent_soft,
        crate::design::palette::accent().gamma_multiply(0.55),
        t * 0.6,
    );
    p.rect_filled(rect, rect.height() / 2.0, fill);
    p.rect_stroke(
        rect,
        rect.height() / 2.0,
        Stroke::new(1.4, crate::design::palette::accent()),
        egui::StrokeKind::Inside,
    );
    crate::components::focus_ring(p, &resp, rect.height() / 2.0);
    Token::Control.paint(p, rect.center(), Align2::CENTER_CENTER, label, pal.fg);
    a11y_label(&resp, label);
    resp
}

/// The neutral secondary button (dialog "Cancel"/"Revert" tier).
pub fn button_secondary(ui: &mut egui::Ui, w: f32, label: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, crate::design::geometry::Height::Button.pt()), Sense::click());
    let t = hover_t(ui, &resp);
    let pal = crate::design::palette::current();
    let p = ui.painter();
    p.rect_filled(rect, rect.height() / 2.0, lerp_color(pal.well, pal.edge, t));
    p.rect_stroke(
        rect,
        rect.height() / 2.0,
        Stroke::new(1.0, pal.edge),
        egui::StrokeKind::Inside,
    );
    crate::components::focus_ring(p, &resp, rect.height() / 2.0);
    Token::Control.paint(p, rect.center(), Align2::CENTER_CENTER, label, pal.fg);
    a11y_label(&resp, label);
    resp
}

/// Emphasis tier for a compact [`chip`].
pub enum ChipKind {
    /// Quiet glass; warms to the accent on hover (Reveal, Interp…).
    Neutral,
    /// Confirmed/success state: a durable positive assertion that remains reversible.
    Success,
    /// Destructive: muted at rest — the danger colour appears only on hover, so the bar
    /// isn't a row of permanent red alarms (Clear, Exclude).
    Danger,
}

/// Emphasis tier for a compact dashboard toolbar action.
///
/// `Copy`, carried over from the duplicate `toolbar.rs` twin this absorbed on 2026-08-20: a
/// fieldless emphasis tier that a caller has to clone to use twice is friction with no
/// meaning behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarActionKind {
    /// Ordinary action: quiet at rest, with a subtle neutral lift in tone on hover.
    Neutral,
    /// Active filter/toggle: soft accent fill and a durable accent ring.
    Selected,
    /// Destructive action: quiet at rest, danger color revealed on hover.
    Danger,
}

/// A compact icon-led dashboard toolbar action.
///
/// This is deliberately shorter than dialog buttons and more informative than a bare icon:
/// the 30 pt body carries a 15 pt vector glyph, a concise visible label, restrained hover
/// feedback, an explicit accessible name, and a tooltip. Use [`toolbar_icon_action`] when
/// the neighboring control already supplies the context and only the glyph should remain.
/// The accessible name may add context but must contain `visible_label`; the constructor
/// enforces WCAG 2.2 SC 2.5.3 before painting.
pub fn toolbar_action(
    ui: &mut egui::Ui,
    icon: crate::design::icons::Icon,
    visible_label: &str,
    accessible_label: crate::components::labels::A11y<'_>,
    tooltip: crate::components::labels::Tooltip<'_>,
    kind: ToolbarActionKind,
) -> egui::Response {
    let (accessible_label, tooltip) = (accessible_label.0, tooltip.0);
    crate::components::labels::assert_visible_label_in_name(visible_label, accessible_label);
    let resp = toolbar_action_impl(ui, icon, Some(visible_label), tooltip, kind, None);
    a11y_label(&resp, accessible_label);
    resp
}

/// A compact icon-led action whose visible width is stable across label changes.
///
/// Use this for a selector whose current choice is painted in the trigger. A changing trigger
/// must not make the adjacent search lane jump as the user chooses a different option.
pub fn toolbar_action_min_width(
    ui: &mut egui::Ui,
    icon: crate::design::icons::Icon,
    visible_label: &str,
    accessible_label: crate::components::labels::A11y<'_>,
    tooltip: crate::components::labels::Tooltip<'_>,
    kind: ToolbarActionKind,
    min_width: f32,
) -> egui::Response {
    let (accessible_label, tooltip) = (accessible_label.0, tooltip.0);
    crate::components::labels::assert_visible_label_in_name(visible_label, accessible_label);
    let resp = toolbar_action_impl(
        ui,
        icon,
        Some(visible_label),
        tooltip,
        kind,
        Some(min_width),
    );
    a11y_label(&resp, accessible_label);
    resp
}

/// Icon-led menu row with stable padding and a trailing selected mark.
pub fn toolbar_menu_item(
    ui: &mut egui::Ui,
    icon: crate::design::icons::Icon,
    label: &str,
    selected: bool,
) -> egui::Response {
    const HEIGHT: f32 = crate::design::geometry::Height::Control.pt();
    const PAD: f32 = 12.0;
    const ICON: f32 = 15.0;
    const GAP: f32 = 10.0;
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(180.0), HEIGHT),
        Sense::click(),
    );
    let pal = crate::design::palette::current();
    let t = hover_t(ui, &resp);
    let radius = crate::design::geometry::Radius::Inset;
    if selected {
        ui.painter().rect_filled(rect, radius, pal.selected_ground());
    } else if t > 0.0 {
        ui.painter()
            .rect_filled(rect, radius, pal.hover_ground().gamma_multiply(t));
    }
    crate::components::focus_ring(ui.painter(), &resp, radius);
    let icon_center = Pos2::new(rect.left() + PAD + ICON * 0.5, rect.center().y);
    crate::design::icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(icon_center, Vec2::splat(ICON)),
        icon,
        pal.fg_dim,
    );
    Token::Control.paint(
        ui.painter(),
        Pos2::new(icon_center.x + ICON * 0.5 + GAP, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        pal.fg,
    );
    if selected {
        crate::design::icons::draw_icon(
            ui.painter(),
            Rect::from_center_size(
                Pos2::new(rect.right() - PAD - ICON * 0.5, rect.center().y),
                Vec2::splat(ICON),
            ),
            crate::design::icons::Icon::Complete,
            crate::design::palette::accent(),
        );
    }
    // WCAG 2.2 SC 4.1.2: `selected` is real state a screen reader must be able to read, not
    // only a checkmark glyph — `a11y_label` alone named the row but exposed no Toggled
    // value, so the Theme popup's current pick was indistinguishable from its alternatives
    // in the accessibility tree (Calculator's a11y sweep, `src/calculator/src/a11y_sweep_tests.rs`).
    a11y_toggle(&resp, label, selected);
    resp
}

/// Icon-only form of [`toolbar_action`]. The accessible name and tooltip remain mandatory.
pub fn toolbar_icon_action(
    ui: &mut egui::Ui,
    icon: crate::design::icons::Icon,
    accessible_label: crate::components::labels::A11y<'_>,
    tooltip: crate::components::labels::Tooltip<'_>,
    kind: ToolbarActionKind,
) -> egui::Response {
    let (accessible_label, tooltip) = (accessible_label.0, tooltip.0);
    let resp = toolbar_action_impl(ui, icon, None, tooltip, kind, None);
    a11y_label(&resp, accessible_label);
    resp
}

/// Toggle/selectable form of [`toolbar_action`], including the selected state in a11y.
pub fn toolbar_toggle(
    ui: &mut egui::Ui,
    icon: crate::design::icons::Icon,
    visible_label: &str,
    accessible_label: crate::components::labels::A11y<'_>,
    tooltip: crate::components::labels::Tooltip<'_>,
    selected: bool,
) -> egui::Response {
    let (accessible_label, tooltip) = (accessible_label.0, tooltip.0);
    crate::components::labels::assert_visible_label_in_name(visible_label, accessible_label);
    let kind = if selected {
        ToolbarActionKind::Selected
    } else {
        ToolbarActionKind::Neutral
    };
    let resp = toolbar_action_impl(ui, icon, Some(visible_label), tooltip, kind, None);
    a11y_toggle(&resp, accessible_label, selected);
    resp
}

/// Icon-only toggle form of [`toolbar_action`]. Accent belongs to the selected state;
/// pointer hover stays neutral so merely pointing at a filter cannot read as applying it.
pub fn toolbar_icon_toggle(
    ui: &mut egui::Ui,
    icon: crate::design::icons::Icon,
    accessible_label: crate::components::labels::A11y<'_>,
    tooltip: crate::components::labels::Tooltip<'_>,
    selected: bool,
) -> egui::Response {
    let (accessible_label, tooltip) = (accessible_label.0, tooltip.0);
    let kind = if selected {
        ToolbarActionKind::Selected
    } else {
        ToolbarActionKind::Neutral
    };
    let resp = toolbar_action_impl(ui, icon, None, tooltip, kind, None);
    a11y_toggle(&resp, accessible_label, selected);
    resp
}

/// Semantic state families for [`compact_state_button`].
///
/// Both are true 24-point controls with identical geometry. `Accent` marks a selected/solo
/// state; `Completion` marks a durable finished state with the palette's success colour. Keeping
/// these as named families prevents callers from rebuilding state chrome from arbitrary colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompactStateButtonKind {
    /// Ordinary selectable state, accented while active.
    Accent(bool),
    /// Completion state, success-coloured while complete.
    Completion(bool),
}

impl CompactStateButtonKind {
    fn selected(self) -> bool {
        match self {
            Self::Accent(selected) | Self::Completion(selected) => selected,
        }
    }
}

fn compact_state_button_style(
    kind: CompactStateButtonKind,
) -> (Color32, Stroke, Color32) {
    let palette = crate::design::palette::current();
    match kind {
        CompactStateButtonKind::Accent(true) => (
            palette.accent_soft,
            Stroke::new(1.0, crate::design::palette::accent()),
            palette.fg,
        ),
        CompactStateButtonKind::Accent(false) => (
            crate::design::palette::overstage_button(),
            Stroke::new(1.0, crate::design::palette::overstage_ring()),
            // `fg_faint` reaches 4.48:1 against the dark over-stage fill: just below
            // SC 1.4.3's 4.5:1 floor for this 13px medium label. Inactive is not disabled,
            // so its state must remain ordinary text contrast rather than borrowing a
            // disabled-text exception that WCAG does not offer.
            palette.fg_dim,
        ),
        CompactStateButtonKind::Completion(true) => (
            // The completed label is 13px medium text. A 24% success wash leaves Light at
            // only 3.55:1. Even 10% reaches merely 4.27:1 in Light, so keep the state cue
            // in the green rim/ink and make its fill a quiet 4% wash that preserves the
            // 4.5:1 text floor in every theme.
            palette.ok.gamma_multiply(0.04),
            Stroke::new(1.0, palette.ok),
            palette.ok,
        ),
        CompactStateButtonKind::Completion(false) => (
            crate::design::palette::overstage_button(),
            Stroke::new(1.0, crate::design::palette::overstage_ring()),
            palette.fg_dim,
        ),
    }
}

/// A compact 24-point semantic state button for dense over-stage rosters.
///
/// The visible `label` may be a short glyph; `accessible_label` is always applied separately and
/// the selected/completed state is exposed as toggle state. Callers may attach hover help to the
/// returned response, but size, 5-point radius, typography, and state chrome belong here.
pub fn compact_state_button(
    ui: &mut egui::Ui,
    label: &str,
    accessible_label: crate::components::labels::A11y<'_>,
    kind: CompactStateButtonKind,
) -> egui::Response {
    // The two inherited Layers controls are square state marks, not pills: preserve their
    // 5-point corner exactly here rather than misnaming it `Radius::Inset` (that tier is for
    // non-interactive fills) or snapping it to a 12-point half-height capsule.
    const CORNER: u8 = 5;
    let (fill, stroke, text) = compact_state_button_style(kind);
    let response = ui.add_sized(
        [24.0, 24.0],
        egui::Button::new(Token::Control.rich(label, crate::design::palette::current()).color(text))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(egui::CornerRadius::same(CORNER)),
    );
    hover_t(ui, &response);
    crate::components::focus_ring(ui.painter(), &response, CORNER);
    a11y_toggle(&response, accessible_label.0, kind.selected());
    response
}

fn toolbar_action_impl(
    ui: &mut egui::Ui,
    icon: crate::design::icons::Icon,
    visible_label: Option<&str>,
    tooltip: &str,
    kind: ToolbarActionKind,
    min_width: Option<f32>,
) -> egui::Response {
    const HEIGHT: f32 = crate::design::geometry::Height::Control.pt();
    const ICON: f32 = 15.0;
    const PAD: f32 = 9.0;
    const GAP: f32 = 7.0;
    let text_w = visible_label.map_or(0.0, |label| {
        Token::Control
            .layout_no_wrap(ui.painter(), label, Color32::WHITE)
            .size()
            .x
    });
    let natural_width = if visible_label.is_some() {
        PAD * 2.0 + ICON + GAP + text_w
    } else {
        HEIGHT
    };
    let width = min_width.unwrap_or(0.0).max(natural_width);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, HEIGHT), Sense::click());
    let t = hover_t(ui, &resp);
    let pal = crate::design::palette::current();
    let rest = pal.panel;
    let hover = pal.edge;
    let quiet_ink = pal.fg_dim;
    let (fill, ring, ink) = match kind {
        ToolbarActionKind::Neutral => (
            lerp_color(rest, hover, t),
            lerp_color(glass_ring(), pal.edge, t),
            lerp_color(quiet_ink, pal.fg, t),
        ),
        ToolbarActionKind::Selected => (
            lerp_color(
                pal.accent_soft,
                crate::design::palette::accent().gamma_multiply(0.28),
                t,
            ),
            lerp_color(
                crate::design::palette::accent().gamma_multiply(0.72),
                crate::design::palette::accent(),
                t,
            ),
            pal.fg,
        ),
        ToolbarActionKind::Danger => (
            lerp_color(rest, pal.danger.gamma_multiply(0.20), t),
            lerp_color(glass_ring(), pal.danger.gamma_multiply(0.82), t),
            lerp_color(quiet_ink, pal.danger, t),
        ),
    };
    // Hover is deliberately color-only. Motion plus a cyan underline made a neutral action
    // look selected; accent belongs to focus and durable selected state, not pointer travel.
    let painted = rect;
    let p = ui.painter();
    p.rect_filled(painted, HEIGHT / 2.0, fill);
    p.rect_stroke(
        painted,
        HEIGHT / 2.0,
        Stroke::new(1.0, ring),
        egui::StrokeKind::Inside,
    );
    crate::components::focus_ring(p, &resp, HEIGHT / 2.0);
    let icon_center_x = if visible_label.is_some() {
        painted.left() + PAD + ICON * 0.5
    } else {
        painted.center().x
    };
    crate::design::icons::draw_icon(
        p,
        Rect::from_center_size(
            Pos2::new(icon_center_x, painted.center().y),
            Vec2::splat(ICON),
        ),
        icon,
        ink,
    );
    if let Some(label) = visible_label {
        Token::Control.paint(
            p,
            Pos2::new(icon_center_x + ICON * 0.5 + GAP, painted.center().y),
            Align2::LEFT_CENTER,
            label,
            ink,
        );
    }
    crate::components::tooltip(resp, tooltip)
}

/// A compact top-bar action pill (~26px) — the small sibling of [`button_primary`]/
/// [`button_secondary`], sized to a chrome row instead of a dialog. Glass at rest,
/// animated hover; the danger tier reveals its red only under the pointer.
pub fn chip(ui: &mut egui::Ui, label: &str, kind: ChipKind) -> egui::Response {
    chip_named(ui, label, crate::components::labels::A11y(label), kind)
}

/// [`chip`] whose ACCESSIBLE name differs from its visible text — for a short verb whose
/// object is only implied by the row it sits in. "Export…" is a complete label on the page
/// (the row above it says what is exported) and an incomplete one in the accessibility tree,
/// where it collided outright with File ▸ Export… — two different actions, one name, and in
/// Spanish two identical "Exportar…" nodes (caught by
/// `kittest_preferences_locale_applies_live_and_stays_accessible`, 2026-08-19). Same
/// argument `icon_button_at` already makes for pictographs: the visible mark is not always
/// the name. Attaching `a11y_label` after `chip` does NOT work — `paint_chip` names the
/// control from inside, and the first registration is the one accesskit keeps.
/// The longer name must still contain `label`; speech input has to work with the word a person
/// can see, and this constructor rejects a mismatch before painting.
pub fn chip_named(
    ui: &mut egui::Ui,
    label: &str,
    accessible_label: crate::components::labels::A11y<'_>,
    kind: ChipKind,
) -> egui::Response {
    let accessible_label = accessible_label.0;
    crate::components::labels::assert_visible_label_in_name(label, accessible_label);
    let galley = Token::Control.layout_no_wrap(ui.painter(), label, Color32::WHITE);
    let (_rect, resp) =
        ui.allocate_exact_size(Vec2::new(galley.size().x + 22.0, crate::design::geometry::Height::Chip.pt()), Sense::click());
    paint_chip(ui, &resp, label, accessible_label, kind);
    resp
}

/// Emphasis for [`icon_button_at`] — which of a surface's actions is the dominant intent.
pub enum IconButtonKind {
    /// The card's dominant action: a filled accent square. One per card, at most.
    Primary,
    /// The alternative destination: quiet glass that warms toward the accent on hover.
    Secondary,
}

/// A 26 pt square ICON action button at an explicit position (painter-driven cards, same
/// reason as [`chip_at`]: a nested child `Ui` would feed its bounds back into the grid).
///
/// `label` is never painted: it is the accessible name, and `tooltip` is the hover help, so
/// an icon-only control announces what it does to a screen reader AND to a pointer. Neither
/// is optional — AccessKit labels are not, and a bare pictograph is not self-explanatory.
///
/// The tooltip was a mandatory ARGUMENT rather than a chained `.on_hover_text(…)` after this
/// doc comment spent months describing hover help the function never attached: four of six
/// call sites had quietly added their own, one had none, and the doc read as though the
/// control handled it. A promise every caller has to keep by hand is not a contract, so the
/// signature keeps it now, with no empty-string opt-out: an icon-only control is the one
/// case where hover help is never optional, because the glyph is the entire label.
pub fn icon_button_at(
    ui: &mut egui::Ui,
    top_left: Pos2,
    id_source: impl std::hash::Hash,
    icon: crate::design::icons::Icon,
    label: &str,
    tooltip: crate::components::labels::Tooltip<'_>,
    kind: &IconButtonKind,
) -> egui::Response {
    let tooltip = tooltip.0;
    let rect = Rect::from_min_size(top_left, Vec2::splat(crate::design::geometry::Height::Chip.pt()));
    let resp = ui.interact(rect, ui.id().with(id_source), Sense::click());
    let t = hover_t(ui, &resp);
    let pal = crate::design::palette::current();
    let (fill, ring, ink) = match kind {
        IconButtonKind::Primary => (
            lerp_color(
                crate::design::palette::accent().gamma_multiply(0.85),
                crate::design::palette::accent(),
                t,
            ),
            lerp_color(crate::design::palette::accent(), pal.fg, t * 0.4),
            pal.on_accent,
        ),
        IconButtonKind::Secondary => (
            lerp_color(glass_btn(), glass_btn_hover(), t),
            lerp_color(
                glass_ring(),
                crate::design::palette::accent().gamma_multiply(0.5),
                t,
            ),
            lerp_color(pal.fg_dim, pal.fg, t),
        ),
    };
    let p = ui.painter();
    p.rect_filled(rect, rect.height() / 2.0, fill);
    p.rect_stroke(
        rect,
        rect.height() / 2.0,
        Stroke::new(1.0, ring),
        egui::StrokeKind::Inside,
    );
    crate::components::focus_ring(p, &resp, rect.height() / 2.0);
    crate::design::icons::draw_icon(p, rect.shrink(7.0), icon, ink);
    a11y_label(&resp, label);
    crate::components::tooltip(resp, tooltip)
}

/// The band's hairline between control clusters — facet groups, or filters from sort.
/// Whitespace alone lets unrelated controls read as one pill soup.
///
/// Lived in `dashboard_search_ui.rs` until a second application needed a band and had
/// nowhere to get one. Its 10 pt shoulders and 1x16 rule are the values Studio has always
/// painted, moved rather than redesigned, so no band moves a pixel.
pub fn band_group_rule(ui: &mut egui::Ui) {
    rule_apart(ui, 10.0);
}

/// [`band_group_rule`] with this much space added on each side.
pub(crate) fn rule_apart(ui: &mut egui::Ui, shoulder: f32) {
    const RULE: Vec2 = Vec2::new(1.0, 16.0);

    ui.add_space(shoulder);
    let (rule, _) = ui.allocate_exact_size(RULE, Sense::hover());
    ui.painter()
        .rect_filled(rule, 0.0, crate::design::palette::current().edge);
    ui.add_space(shoulder);
}

/// Fit `text` to `max_w` under `token`, cutting on a CHARACTER boundary and appending an
/// ellipsis when it must. Returns the string to paint and whether anything was cut (the
/// caller owes a tooltip carrying the full text when it was).
///
/// A hard clip rect — what dashboard cards used to do — amputates mid-glyph and gives the
/// reader no signal that a name continues; "Bone Marrow Cy" and "Bone Marrow Cytology" look
/// equally complete. Binary search over char boundaries costs ~6 cached layouts.
pub fn ellipsize(p: &egui::Painter, token: Token, text: &str, max_w: f32) -> (String, bool) {
    let width = |s: &str| {
        token
            .layout_no_wrap(p, s.to_string(), Color32::WHITE)
            .size()
            .x
    };
    if max_w <= 0.0 {
        return (String::new(), !text.is_empty());
    }
    if width(text) <= max_w {
        return (text.to_string(), false);
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = usize::midpoint(lo + 1, hi);
        let candidate: String = chars[..mid].iter().collect::<String>() + "…";
        if width(&candidate) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    (chars[..lo].iter().collect::<String>() + "…", true)
}

/// A [`chip`] painted at an explicit position without advancing the parent's layout cursor.
/// Use this inside painter-driven cards: a nested child `Ui` would feed its small action-row
/// bounds back into the surrounding grid and pull the next card over the current one.
pub fn chip_at(
    ui: &mut egui::Ui,
    pos: Pos2,
    id_source: impl std::hash::Hash,
    label: &str,
    kind: ChipKind,
) -> egui::Response {
    let galley = Token::Control.layout_no_wrap(ui.painter(), label, Color32::WHITE);
    let rect = Rect::from_min_size(pos, Vec2::new(galley.size().x + 22.0, crate::design::geometry::Height::Chip.pt()));
    let resp = ui.interact(rect, ui.id().with(id_source), Sense::click());
    paint_chip(ui, &resp, label, label, kind);
    resp
}

fn paint_chip(
    ui: &mut egui::Ui,
    resp: &egui::Response,
    label: &str,
    accessible_label: &str,
    kind: ChipKind,
) {
    let rect = resp.rect;
    let t = hover_t(ui, resp);
    let pal = crate::design::palette::current();
    let rest_ink = pal.fg_dim;
    let (fill, ring, ink) = match kind {
        ChipKind::Neutral => (
            lerp_color(glass_btn(), glass_btn_hover(), t),
            lerp_color(
                glass_ring(),
                crate::design::palette::accent().gamma_multiply(0.5),
                t,
            ),
            lerp_color(rest_ink, pal.fg, t),
        ),
        ChipKind::Success => (
            lerp_color(pal.ok.gamma_multiply(0.22), pal.ok.gamma_multiply(0.32), t),
            lerp_color(pal.ok.gamma_multiply(0.72), pal.ok, t),
            lerp_color(pal.ok, pal.fg, t),
        ),
        ChipKind::Danger => (
            lerp_color(glass_btn(), pal.danger.gamma_multiply(0.22), t),
            lerp_color(glass_ring(), pal.danger.gamma_multiply(0.7), t),
            lerp_color(rest_ink, pal.danger, t),
        ),
    };
    let p = ui.painter();
    p.rect_filled(rect, rect.height() / 2.0, fill);
    p.rect_stroke(
        rect,
        rect.height() / 2.0,
        Stroke::new(1.0, ring),
        egui::StrokeKind::Inside,
    );
    crate::components::focus_ring(p, resp, rect.height() / 2.0);
    Token::Control.paint(p, rect.center(), Align2::CENTER_CENTER, label, ink);
    a11y_label(resp, accessible_label);
}

/// Debug-build ledger: within one nav sequence (one parent `Ui`, one pass), no two
/// rows may wear the same icon. Six rows in one identical gear is a rail that says
/// nothing — an icon that does not distinguish is not an icon (owner rule,
/// 2026-08-31, from exactly that screenshot). A duplicate is a first-frame dev
/// crash here, not a review comment, matching `control_row`'s stance; release
/// builds skip the ledger entirely.
#[cfg(debug_assertions)]
fn assert_distinct_nav_icon(ui: &egui::Ui, icon: crate::design::icons::Icon, label: &str) {
    let pass = ui.ctx().cumulative_pass_nr();
    // `unique_id`, not `id`: egui salts every unsalted child `Ui` with the same word, so
    // three sibling rails painted in one loop share an `id` and would read as one rail.
    // The sequence the rule is about is the rows of ONE `Ui`, which `unique_id` names.
    let key = ui.unique_id().with("kit_nav_icon_ledger");
    ui.ctx().data_mut(|data| {
        let entry = data
            .get_temp_mut_or_insert_with::<(u64, Vec<crate::design::icons::Icon>)>(key, || {
                (pass, Vec::new())
            });
        if entry.0 != pass {
            *entry = (pass, Vec::new());
        }
        assert!(
            !entry.1.contains(&icon),
            "nav rail duplicate: row {label:?} wears {icon:?}, already worn by an \
             earlier row in this sequence — every nav item must carry a DISTINCT icon"
        );
        entry.1.push(icon);
    });
}
