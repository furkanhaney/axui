//! Shared layout frames. A surface chooses a semantic frame here instead of re-deriving
//! fill, edge, radius, and margin from raw egui frame primitives.

use egui::containers::frame::Prepared;
use egui::{Color32, Frame, Margin, Stroke};

use crate::design::geometry::{Pad, Radius};

fn overstage_visuals(theme: u8) -> egui::Visuals {
    let mut visuals = if theme == 1 {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    let palette = crate::design::palette::palette(theme);
    visuals.panel_fill = palette.bg;
    visuals.window_fill = palette.panel;
    visuals.extreme_bg_color = palette.well;
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.window_shadow = egui::epaint::Shadow::NONE;
    visuals
}

/// The persistent read-only warning at the top of the application — the loudest surface in
/// the kit, and the only one that is not scoped to a page.
///
/// Use it for a condition the reader cannot act their way out of from here: an expired
/// licence, a read-only session. For something wrong with the thing in front of them, that
/// is [`danger_well`]. See [`caution_well`] for the full severity ladder.
pub fn danger_banner() -> Frame {
    Frame::NONE
        .fill(crate::design::palette::current().danger_fill)
        .inner_margin(Pad::by(Pad::Snug, Pad::Tight))
}

/// The timeline strip floating above image pixels.
pub fn overstage_bar() -> Frame {
    Frame::NONE.fill(crate::design::palette::glass_bar())
}

/// The theme-aware image-stage surround. Image pixels and annotation colours are unchanged.
pub fn stage() -> Frame {
    Frame::NONE.fill(crate::design::palette::stage_bg())
}

/// The theme-invariant ground behind rendered preview pixels.
///
/// Unlike [`stage`], this frame deliberately stays dark in both themes: a rendered image or
/// 3D preview must be judged against the same surround when application chrome changes. It
/// owns no padding, edge, or rounding, so the preview can consume the complete viewport.
pub fn preview_canvas() -> Frame {
    Frame::NONE.fill(crate::components::preview_canvas_bg())
}

/// The left Scene Builder dock, inset below the shell's pinned home control.
///
/// `top_clearance` is supplied by the shell because it is the sum of that shell's control
/// position and size. The kit owns every other pixel: the fixed dock ground, the wider outer
/// gutter, and the snug viewport-side and bottom gutters.
pub fn scene_builder_observations_dock(top_clearance: i8) -> Frame {
    Frame::NONE
        .fill(crate::design::palette::current().well)
        .inner_margin(Margin {
            left: Pad::Panel.pt(),
            right: Pad::Snug.pt(),
            top: top_clearance,
            bottom: Pad::Snug.pt(),
        })
}

/// The right Scene Builder editor dock: the mirror of
/// [`scene_builder_observations_dock`] without the shell-control clearance.
pub fn scene_builder_body_editor_dock() -> Frame {
    Frame::NONE
        .fill(crate::design::palette::current().well)
        .inner_margin(Margin {
            left: Pad::Snug.pt(),
            right: Pad::Panel.pt(),
            top: Pad::Snug.pt(),
            bottom: Pad::Snug.pt(),
        })
}

/// A zero-chrome application menu bar that follows egui's live panel fill.
///
/// This intentionally accepts the current [`egui::Style`] instead of reading the kit palette:
/// during a theme transition egui's live panel fill can lead or trail palette installation by
/// one frame, and the title bar must remain joined to the stock panels in that frame.
pub fn menu_bar(style: &egui::Style) -> Frame {
    Frame::NONE.fill(style.visuals.panel_fill)
}

/// The theme-aware full-screen application background behind dashboard content.
pub fn app_background() -> Frame {
    Frame::NONE.fill(crate::design::palette::current().bg)
}

/// Over-stage chrome (labeling panel, layers, dock, top bar, HUDs) follows the application
/// theme. Wrap the panel contents in this scope so stock egui widgets match the glass.
pub fn overstage_scope<R>(ui: &mut egui::Ui, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.style_mut().visuals = overstage_visuals(crate::design::palette::current_theme());
        f(ui)
    })
    .inner
}

/// Non-wrapping form of [`overstage_scope`]: flips this `Ui` subtree's visuals to the
/// active over-stage style in place. Call as the FIRST line of an over-stage
/// Area/Frame body — no closure, so nothing to mis-nest.
pub fn overstage(ui: &mut egui::Ui) {
    ui.style_mut().visuals = overstage_visuals(crate::design::palette::current_theme());
}

/// A frame that contributes no visual chrome or layout padding.
pub fn transparent() -> Frame {
    Frame::NONE
        .fill(Color32::TRANSPARENT)
        .inner_margin(Margin::symmetric(0, 0))
}

/// Compact feedback shown inside an editor after an attempted operation — the result of
/// something the reader just did, not a standing condition.
///
/// That is the line between this and [`caution_well`]: a well describes state that is true
/// whether or not anyone touched anything, a strip answers "what happened when I pressed
/// that". See [`caution_well`] for the full severity ladder.
pub fn feedback_strip() -> Frame {
    let palette = crate::design::palette::current();
    Frame::NONE
        .fill(palette.panel)
        .corner_radius(Radius::Surface)
        .stroke(Stroke::new(1.0, palette.edge))
        .inner_margin(Pad::Panel.all())
}

/// The selected object's editor card.
pub fn editor_card() -> Frame {
    let palette = crate::design::palette::current();
    Frame::NONE
        .fill(palette.panel)
        .corner_radius(Radius::Surface)
        .stroke(Stroke::new(1.0, palette.edge))
        .inner_margin(Pad::Card.all())
}

/// A compact settings card painted over image or 3-D content.
pub fn overstage_popup() -> Frame {
    Frame::NONE
        .fill(crate::design::palette::overstage_glass(0xF2))
        .corner_radius(Radius::Surface)
        .stroke(Stroke::new(1.0, crate::design::palette::overstage_ring()))
        .inner_margin(Pad::Panel.all())
}

/// A centered modal dialog card over a dimmed application scrim.
pub fn modal_dialog() -> Frame {
    Frame::NONE
        .fill(crate::design::palette::current().panel)
        .corner_radius(Radius::Overlay)
        .stroke(Stroke::new(1.0, crate::components::glass_ring()))
        .inner_margin(Pad::Dialog.all())
        .shadow(egui::epaint::Shadow {
            offset: [0, 18],
            blur: 48,
            spread: 0,
            color: Color32::from_black_alpha(180),
        })
}

/// What a modal layer reported this frame.
pub struct ModalLayer<R> {
    /// The dialog body's return value; `None` only if egui declined to show the window.
    pub inner: Option<R>,
    /// The viewer asked to leave — the scrim was clicked, or Escape was pressed. The
    /// component reports the intent; the caller still decides what leaving means.
    pub dismissed: bool,
}

/// A centered application modal, whole: the scrim that dims and BLOCKS the surface behind
/// it, the layer order that keeps the dim under the card, the centering, the dialog frame,
/// and dismissal by scrim-click or Escape.
///
/// Layer order is the part every call site got subtly wrong on its own. A registered
/// `Order::Middle` area is both visually below the `Foreground` dialog AND behaviorally
/// modal: it consumes the clicks that would otherwise reach the controls behind it. A
/// free-standing foreground painter is drained after areas and dims the dialog itself; no
/// scrim at all leaves a "modal" whose buttons underneath still fire. Eight Studio surfaces
/// each rediscovered part of that with their own ink, and a ninth shipped without a scrim.
///
/// A caller supplies an id, a width, and content. It places nothing and paints no dim.
pub fn modal(id: impl std::hash::Hash, width: f32) -> Modal {
    Modal {
        id: egui::Id::new(id),
        width,
        escape_dismisses: true,
        title: String::new(),
    }
}

/// The modal layer's parameters. Built by [`modal`].
pub struct Modal {
    id: egui::Id,
    width: f32,
    escape_dismisses: bool,
    title: String,
}

impl Modal {
    /// What it is heard as. It draws no title of its own.
    #[must_use]
    pub fn heard_as(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Leave Escape to the dialog's own content. The default is `true`: Escape asks to
    /// leave, and the key is consumed so a second modal cannot also claim it. Pass `false`
    /// when something inside the dialog owns the key — Studio's Preferences does, because
    /// while the keyboard section is capturing a shortcut that Escape cancels the CAPTURE,
    /// and a modal that ate it would close Settings out from under a "Press a key…" prompt.
    #[must_use]
    pub fn escape_dismisses(mut self, dismisses: bool) -> Self {
        self.escape_dismisses = dismisses;
        self
    }

    pub fn show<R>(
        self,
        ctx: &egui::Context,
        body: impl FnOnce(&mut egui::Ui) -> R,
    ) -> ModalLayer<R> {
        let screen = ctx.content_rect();
        // The card keeps to a window that is narrower, frame and all.
        let around = 2.0 * f32::from(Pad::Dialog.pt() + Pad::Panel.pt());
        let width = self.width.min(screen.width() - around).max(0.0);
        let scrim = egui::Area::new(self.id.with("atlas-modal-scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(egui::Pos2::ZERO)
            // The blocker below takes the clicks. An area that did would be a Tab stop of
            // its own, with no name.
            .sense(egui::Sense::hover())
            .show(ctx, |ui| {
                ui.set_clip_rect(screen);
                let response = ui.interact(
                    screen,
                    self.id.with("atlas-modal-block"),
                    egui::Sense::click(),
                );
                ui.painter()
                    .rect_filled(screen, 0.0, crate::design::palette::modal_scrim());
                // WCAG 2.2 SC 4.1.2: same fix as the sheet's backdrop — a real,
                // keyboard-focusable, page-covering click target painted no accessible
                // name before this.
                crate::components::a11y_label(&response, "Dismiss");
                crate::components::focus_ring(ui.painter(), &response, 0.0);
                response
            });
        // The keyboard stays with the dialog: what is dimmed cannot be reached.
        ctx.memory_mut(|memory| memory.set_modal_layer(scrim.response.layer_id));
        let scrim = scrim.inner;

        // An area and not a window: egui makes a window a Tab stop of its own.
        let card = egui::Area::new(self.id.with("atlas-modal-dialog"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(width)
            .sense(egui::Sense::hover())
            .show(ctx, |ui| {
                let heard = ui.unique_id();
                let framed = modal_dialog().show(ui, |ui| {
                    ui.set_width(width);
                    body(ui)
                });
                (framed.inner, heard)
            });
        let (inner, heard) = card.inner;
        crate::components::dialog_node(ctx, heard, &self.title, card.response.rect);

        // After the body, so a control inside the dialog gets first refusal on the key, and
        // consumed, so a second modal in the same frame cannot also read it as its own.
        let escaped = self.escape_dismisses
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));

        ModalLayer {
            inner: Some(inner),
            dismissed: scrim.clicked() || escaped,
        }
    }
}

/// A transient notification card. Errors use the danger wash/ring; informational toasts use
/// the normal panel and glass ring. Geometry and shadow stay identical across both states.
pub fn notification_toast(error: bool) -> Frame {
    let palette = crate::design::palette::current();
    let (fill, ring) = if error {
        (palette.danger_wash, palette.danger_edge)
    } else {
        (palette.panel, crate::components::glass_ring())
    };
    Frame::NONE
        .fill(fill)
        .corner_radius(Radius::Surface)
        .stroke(Stroke::new(1.0, ring))
        .inner_margin(Pad::by(Pad::Panel, Pad::Snug))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: Color32::from_black_alpha(120),
        })
}

/// The inline creation form at the top of the Projects dashboard.
pub fn new_project_form() -> Frame {
    Frame::NONE
        .fill(crate::design::palette::current().panel)
        .corner_radius(Radius::Surface)
        .stroke(Stroke::new(1.0, crate::components::glass_ring()))
        .inner_margin(Pad::Card.all())
}

/// A raised dashboard section or resource card with compact vertical padding.
///
/// This is the bare frame, and a bare egui frame SHRINK-WRAPS: two of these
/// stacked in a column end at different x and the page reads ragged. Unless
/// shrink-wrapping is the point, mount it through [`raised_surface`], which
/// fills the column by construction.
pub fn raised_panel() -> Frame {
    let palette = crate::design::palette::current();
    Frame::new()
        .fill(palette.panel)
        .stroke(Stroke::new(1.0, palette.edge))
        .corner_radius(Radius::Surface)
        .inner_margin(Pad::by(Pad::Card, Pad::Panel))
}

/// A structural dashboard card whose ring marks whether it is the current item.
///
/// This is a frame rather than an interactive card because its body may contain independent
/// editors and actions. `selected` chooses the ground and ring roles; geometry remains fixed so
/// changing the current item never moves its contents.
pub fn selectable_card(selected: bool) -> Frame {
    let palette = crate::design::palette::current();
    Frame::NONE
        .fill(if selected {
            palette.selected_ground()
        } else {
            palette.panel
        })
        .corner_radius(Radius::Surface)
        .stroke(Stroke::new(
            1.0,
            if selected {
                crate::design::palette::accent().gamma_multiply(0.6)
            } else {
                palette.edge
            },
        ))
        .inner_margin(Pad::Card.all())
}

/// A raised card mounted the way cards sit in a column: filling the available
/// width AND capping layout at it, so every card in the column shares one
/// right edge. Panels aligning is not a convention for callers to remember —
/// it is what this function is for (owner, 2026-08-31: "why wouldn't panels
/// align?"). Reach for [`raised_panel`] directly only when shrink-wrapping is
/// deliberate.
///
/// What this cannot do: forbid overflow. egui frames grow to a child's
/// minimum size, so content that refuses to fit (an unwrappable row wider
/// than the column) still bleeds past the shared edge — the column's owner
/// sizes the column for its content; this keeps everything that CAN fit on
/// one edge.
pub fn raised_surface<R>(
    ui: &mut egui::Ui,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    raised_panel().show(ui, |ui| {
        let column = ui.available_width();
        ui.set_width(column);
        ui.set_max_width(column);
        add(ui)
    })
}

/// A fleet machine row: `raised_panel`'s surface, but with its vertical padding cut to the
/// bone.
///
/// The row's contents are a fixed-height gauge strip that allocates its own exact size, so the
/// frame's job here is the fill and the ring, not the leading — 12 pt above and below would add
/// 20 pt of dead surface to every machine in the fleet list and push the fourth one off the
/// fold. 2 pt is below every `geometry::Pad` tier on purpose: the tiers space content, and this
/// margin is spacing nothing. Naming it here means the next fleet-adjacent surface quotes the
/// same decision instead of typing its own number.
pub fn fleet_machine_panel() -> Frame {
    raised_panel().inner_margin(Margin::symmetric(Pad::Card.pt(), 2))
}

/// Equalize a side-by-side pair whose natural outer heights differ by no more than three
/// standard 32-point data rows. Both panels must already contain their widgets, but neither
/// may have been ended yet. Measuring the complete outer rectangles means this remains exact
/// even if the two semantic frame recipes use different margins or strokes.
///
/// Panels farther apart are different layouts rather than a nearly aligned pair; stretching
/// the short one would create a large false-empty region, so this leaves both untouched.
pub fn equalize_close_peer_heights(first: &mut Prepared, second: &mut Prepared) -> bool {
    const CLOSE_HEIGHT_DELTA: f32 = 3.0 * 32.0;

    let first_outer_height = first.frame.outer_rect(first.content_ui.min_rect()).height();
    let second_outer_height = second
        .frame
        .outer_rect(second.content_ui.min_rect())
        .height();
    let delta = first_outer_height - second_outer_height;
    if delta.abs() > CLOSE_HEIGHT_DELTA {
        return false;
    }
    if delta > 0.0 {
        let bottom = second.content_ui.min_rect().bottom() + delta;
        second.content_ui.expand_to_include_y(bottom);
    } else if delta < 0.0 {
        let bottom = first.content_ui.min_rect().bottom() - delta;
        first.content_ui.expand_to_include_y(bottom);
    }
    true
}

/// A full-width inset well for an editor section.
pub fn editor_well() -> Frame {
    let palette = crate::design::palette::current();
    Frame::new()
        .fill(palette.well)
        .stroke(Stroke::new(1.0, palette.edge))
        .corner_radius(Radius::Surface)
        .inner_margin(Pad::Card.all())
}

/// A compact inset well for one editable key/value pair.
pub fn compact_editor_well() -> Frame {
    let palette = crate::design::palette::current();
    Frame::new()
        .fill(palette.well)
        .stroke(Stroke::new(1.0, palette.edge))
        .corner_radius(Radius::Surface)
        .inner_margin(Pad::by(Pad::Snug, Pad::Tight))
}

/// A full-width single-line command field inside a modal dialog.
///
/// This is taller and rounder than [`compact_editor_well`]: the command is the modal's primary
/// input rather than one cell in a dense key/value editor.
pub fn command_field_well() -> Frame {
    let palette = crate::design::palette::current();
    Frame::new()
        .fill(palette.well)
        .stroke(Stroke::new(1.0, palette.edge))
        .corner_radius(Radius::Surface)
        .inner_margin(Pad::by(Pad::Panel, Pad::Snug))
}

/// A compact caution notice inside a dashboard or editor page: the ordinary well ground
/// with an amber rim.
///
/// Caution keeps the normal surface and only changes its edge — the content is still
/// readable as part of the page. [`danger_well`] tints the GROUND as well, which is the
/// whole difference between the two and the reason they are separate functions rather than
/// one taking a severity flag.
///
/// Pick by what the reader must do, not by how alarming it should look:
///
/// | | scope | what it means |
/// |---|---|---|
/// | [`danger_banner`] | whole application, persistent | a condition you cannot act your way out of here |
/// | [`danger_well`] | one page or card | this thing is broken or destructive |
/// | `caution_well` | one page or card | proceed, but know this |
/// | [`feedback_strip`] | one editor, after an action | what just happened |
/// | [`notification_toast`] | transient, floating | something finished elsewhere |
pub fn caution_well() -> Frame {
    let palette = crate::design::palette::current();
    Frame::new()
        .fill(palette.well)
        .stroke(Stroke::new(1.0, palette.warn))
        .corner_radius(Radius::Surface)
        .inner_margin(Pad::Panel.all())
}

/// A compact danger notice inside a dashboard or editor page: the danger wash as ground,
/// ringed in the danger edge.
///
/// Identical geometry to [`caution_well`] — same radius, same margin — and deliberately so,
/// because a reader should register the severity from colour, not from a shape that also
/// moved. What differs is that danger tints the ground while caution leaves it alone. See
/// [`caution_well`] for the full severity ladder.
pub fn danger_well() -> Frame {
    let palette = crate::design::palette::current();
    Frame::new()
        .fill(palette.danger_wash)
        .stroke(Stroke::new(1.0, palette.danger_edge))
        .corner_radius(Radius::Surface)
        .inner_margin(Pad::Panel.all())
}

/// A small caller-coloured detail chip (Campaign's per-frame medal breakdown). Distinct
/// from every other frame here because the colour is the caller's argument, not a fixed
/// palette role: the fill and stroke are derived from one passed-in colour instead of
/// naming a semantic surface, so no palette-driven recipe above can stand in for it.
pub fn medal_detail_pill(color: Color32) -> Frame {
    Frame::NONE
        .fill(color.gamma_multiply(0.18))
        .corner_radius(Radius::Surface)
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.7)))
        .inner_margin(Pad::by(Pad::Snug, Pad::Tight))
}

/// Campaign's medal-threshold chip and its text ink.
///
/// A reached threshold carries the caller's medal colour through ground, ring, and text. An
/// unreached threshold returns to quiet palette roles while retaining identical geometry, so
/// earning a medal changes state without moving the row.
pub fn campaign_medal_threshold_pill(color: Color32, lit: bool) -> (Frame, Color32) {
    let palette = crate::design::palette::current();
    let (fill, ring, text) = if lit {
        (color.gamma_multiply(0.28), color, color)
    } else {
        (palette.panel, palette.edge, palette.fg_faint)
    };
    (
        Frame::NONE
            .fill(fill)
            .corner_radius(Radius::Surface)
            .stroke(Stroke::new(1.0, ring))
            .inner_margin(Pad::by(Pad::Panel, Pad::Tight)),
        text,
    )
}

/// The outermost card for Campaign's full-screen briefing and debrief overlays. Distinct
/// from [`modal_dialog`] by scale, not role: both are centred glass cards over a dimmed
/// scrim, but this one is sized for a whole-screen teaching moment (a live diagram beside
/// the copy), one step past a modal's radius, margin and shadow reach.
pub fn campaign_card_frame() -> Frame {
    Frame::NONE
        .fill(crate::design::palette::current().panel)
        .corner_radius(Radius::Overlay)
        .stroke(Stroke::new(1.0, crate::components::glass_ring()))
        // Deliberately roomier than `Pad::Dialog`: a whole-screen briefing, one step past a modal.
        .inner_margin(Margin::same(30))
        .shadow(egui::epaint::Shadow {
            offset: [0, 24],
            blur: 64,
            spread: 0,
            color: Color32::from_black_alpha(200),
        })
}

/// A floating glass panel anchored over the stage — the labeling picker and the layers panel,
/// both `Area`s that hang above image pixels rather than docking with the rest of the chrome.
/// One step lighter than [`overstage_popup`]: same ring and inset, a softer glass (0xF0 vs
/// 0xF2) and one tier larger radius, because these are read as floating siblings of the stage
/// itself rather than a settings card sitting on top of it.
pub fn overstage_flyout_panel() -> Frame {
    Frame::NONE
        .fill(crate::design::palette::overstage_glass(0xF0))
        .corner_radius(Radius::Surface)
        .stroke(Stroke::new(1.0, crate::design::palette::overstage_ring()))
        .inner_margin(Pad::Panel.all())
}

/// A compact fold-out instrument card over the stage — Calipers and the devtools drawer, both
/// a pinned-width card that collapses to its title. Distinct from [`overstage_flyout_panel`] by
/// one radius tier (a card, not a panel) and from [`overstage_popup`] by glass depth (0xF0 vs
/// 0xF2) and a tighter inset (10 vs 12): an instrument reads as thinner glass than a settings
/// popup, not a smaller version of it.
pub fn overstage_instrument_card() -> Frame {
    Frame::NONE
        .fill(crate::design::palette::overstage_glass(0xF0))
        .corner_radius(Radius::Surface)
        .stroke(Stroke::new(1.0, crate::design::palette::overstage_ring()))
        .inner_margin(Pad::Panel.all())
}

/// The full-screen keyboard-shortcuts help sheet. Distinct from every other over-stage card by
/// depth (0xF6, the densest glass in the tree — this sheet sits above image pixels AND every
/// other floating panel while they stay open behind it) and by scale (`Pad::Dialog`'s full
/// breathing room, because the content is a scrolling reference document, not a compact form).
pub fn help_sheet() -> Frame {
    Frame::NONE
        .fill(crate::design::palette::overstage_glass(0xF6))
        .corner_radius(Radius::Surface)
        .stroke(Stroke::new(1.0, crate::design::palette::overstage_ring()))
        .inner_margin(Pad::Dialog.all())
}

/// The dashboard's collapsible left navigation rail. The one frame in the kit whose margin is
/// itself a per-call decision rather than a fixed tier: narrower on both sides when collapsed
/// to an icon-only rail, and a taller top inset on macOS to clear the in-app brand header that
/// only that platform draws. Named here anyway, rather than left inline, because "which panel
/// owns the nav's chrome" should still have one answer even though its shape is conditional.
pub fn nav_panel(collapsed: bool) -> Frame {
    let palette = crate::design::palette::current();
    Frame::NONE.fill(palette.well).inner_margin(Margin {
        // 7 collapsed: the icon rail's own gutter, narrower than any `Pad` tier.
        left: if collapsed { 7 } else { Pad::Dialog.pt() },
        right: if collapsed { 7 } else { Pad::Card.pt() },
        // 8, not 10: the scope selector's top then sits exactly where the reserved
        // band seats its 30 pt controls ((46 - 30) / 2), so the two align across the
        // sidebar seam instead of drifting 2 pt apart.
        top: if cfg!(target_os = "macos") {
            22
        } else {
            Pad::Snug.pt()
        },
        bottom: Pad::Dialog.pt(),
    })
}

/// Continue the navigation/content boundary from the top of a central body downward.
/// Dashboard chrome uses this after suppressing the nav panel's full-height separator so
/// a reserved top band can flow into the rail without a vertical line through their header.
pub fn left_edge_separator(ui: &egui::Ui) {
    let rect = ui.max_rect();
    ui.painter().vline(
        rect.left(),
        rect.y_range(),
        Stroke::new(1.0, crate::design::palette::current().edge),
    );
}

/// These frames are pure `egui::Frame` constructors with no `Ui` involved, so the
/// contract worth asserting is the one that actually varies between them: which fill,
/// stroke, corner radius and margin each semantic surface carries. A mixed-up pair (say,
/// `editor_card`'s deeper well painted with `feedback_strip`'s tighter corner) would still
/// compile and still "work" — only a value-level assertion catches it.
#[cfg(test)]
mod tests {
    use super::*;
    use egui::CornerRadius;

    #[test]
    fn danger_banner_fills_with_the_danger_ground_and_pads_symmetrically() {
        let frame = danger_banner();
        assert_eq!(frame.fill, crate::design::palette::current().danger_fill);
        assert_eq!(frame.inner_margin, Pad::by(Pad::Snug, Pad::Tight));
    }

    #[test]
    fn overstage_visuals_follow_dark_and_light_themes() {
        let dark = overstage_visuals(0);
        assert!(dark.dark_mode);
        assert_eq!(dark.panel_fill, crate::design::palette::DARK.bg);

        let light = overstage_visuals(1);
        assert!(!light.dark_mode);
        assert_eq!(light.panel_fill, crate::design::palette::LIGHT.bg);
        assert_eq!(light.window_fill, crate::design::palette::LIGHT.panel);
        assert_eq!(light.extreme_bg_color, crate::design::palette::LIGHT.well);
    }

    #[test]
    fn overstage_bar_uses_the_active_overstage_bar() {
        let frame = overstage_bar();
        assert_eq!(frame.fill, crate::design::palette::glass_bar());
        assert_eq!(frame.inner_margin, Margin::ZERO);
    }

    #[test]
    fn stage_uses_the_active_stage_backdrop_with_no_chrome() {
        let frame = stage();
        assert_eq!(frame.fill, crate::design::palette::stage_bg());
        assert_eq!(frame.stroke.width, 0.0);
        assert_eq!(frame.inner_margin, Margin::ZERO);
    }

    #[test]
    fn preview_canvas_keeps_the_render_ground_fixed_and_chromeless_in_every_theme() {
        for theme in [0, 1, 2, 3] {
            crate::design::palette::set_current_theme(theme);
            let frame = preview_canvas();
            assert_eq!(frame.fill, Color32::from_rgb(0x0a, 0x0b, 0x0e));
            assert_eq!(frame.fill, crate::components::preview_canvas_bg());
            assert_eq!(frame.stroke.width, 0.0);
            assert_eq!(frame.corner_radius, CornerRadius::ZERO);
            assert_eq!(frame.inner_margin, Margin::ZERO);
        }
        crate::design::palette::set_current_theme(0);
    }

    #[test]
    fn scene_builder_docks_preserve_their_asymmetric_gutters_and_shell_clearance() {
        let left = scene_builder_observations_dock(62);
        let right = scene_builder_body_editor_dock();
        let ground = crate::design::palette::current().well;

        assert_eq!(left.fill, ground);
        assert_eq!(right.fill, ground);
        assert_eq!(left.stroke.width, 0.0);
        assert_eq!(right.stroke.width, 0.0);
        assert_eq!(
            left.inner_margin,
            Margin {
                left: 10,
                right: 8,
                top: 62,
                bottom: 8,
            }
        );
        assert_eq!(
            right.inner_margin,
            Margin {
                left: 8,
                right: 10,
                top: 8,
                bottom: 8,
            }
        );
    }

    #[test]
    fn menu_bar_follows_the_passed_live_style_without_adding_chrome() {
        let mut style = egui::Style::default();
        style.visuals.panel_fill = Color32::from_rgb(0x31, 0x57, 0x79);
        let first = menu_bar(&style);
        assert_eq!(first.fill, style.visuals.panel_fill);
        assert_eq!(first.stroke.width, 0.0);
        assert_eq!(first.corner_radius, CornerRadius::ZERO);
        assert_eq!(first.inner_margin, Margin::ZERO);

        style.visuals.panel_fill = Color32::from_rgb(0x92, 0x48, 0x16);
        assert_eq!(menu_bar(&style).fill, style.visuals.panel_fill);
        assert_ne!(menu_bar(&style).fill, first.fill);
    }

    #[test]
    fn app_background_uses_the_active_theme_ground_with_no_chrome() {
        let frame = app_background();
        assert_eq!(frame.fill, crate::design::palette::current().bg);
        assert_eq!(frame.stroke.width, 0.0);
        assert_eq!(frame.inner_margin, Margin::ZERO);
    }

    #[test]
    fn transparent_frame_paints_and_pads_nothing() {
        let frame = transparent();
        assert_eq!(frame.fill, Color32::TRANSPARENT);
        assert_eq!(frame.inner_margin, Margin::symmetric(0, 0));
        assert_eq!(frame.stroke.width, 0.0);
    }

    #[test]
    fn feedback_strip_matches_its_card_fill_stroke_and_radius() {
        let palette = crate::design::palette::current();
        let frame = feedback_strip();
        assert_eq!(frame.fill, palette.panel);
        assert_eq!(frame.corner_radius, CornerRadius::from(Radius::Surface));
        assert_eq!(frame.stroke.width, 1.0);
        assert_eq!(frame.stroke.color, palette.edge);
        assert_eq!(frame.inner_margin, Pad::Panel.all());
    }

    #[test]
    fn editor_card_shares_the_card_ground_and_edge_with_a_wider_margin_than_feedback() {
        let palette = crate::design::palette::current();
        let card = editor_card();
        assert_eq!(card.fill, palette.panel);
        assert_eq!(card.corner_radius, CornerRadius::from(Radius::Surface));
        assert_eq!(card.stroke.color, palette.edge);
        assert_eq!(card.inner_margin, Pad::Card.all());
        // One card ground and edge; only the margin tells the editor card from a strip.
        assert_eq!(card.fill, feedback_strip().fill);
        assert!(card.inner_margin.left > feedback_strip().inner_margin.left);
    }

    #[test]
    fn selectable_card_changes_only_its_selected_fill_and_ring() {
        for theme in [0, 1, 2, 3] {
            crate::design::palette::set_current_theme(theme);
            let palette = crate::design::palette::current();
            let idle = selectable_card(false);
            let selected = selectable_card(true);

            assert_eq!(idle.fill, palette.panel);
            assert_eq!(idle.stroke, Stroke::new(1.0, palette.edge));
            assert_eq!(selected.fill, palette.selected_ground());
            assert_ne!(selected.fill, idle.fill);
            assert_eq!(
                selected.stroke,
                Stroke::new(1.0, crate::design::palette::accent().gamma_multiply(0.6))
            );
            for frame in [idle, selected] {
                assert_eq!(frame.corner_radius, CornerRadius::from(Radius::Surface));
                assert_eq!(frame.inner_margin, Pad::Card.all());
            }
        }
        crate::design::palette::set_current_theme(0);
    }

    #[test]
    fn overstage_popup_rings_with_the_kit_glass_ring_not_a_palette_edge() {
        let frame = overstage_popup();
        assert_eq!(frame.fill, crate::design::palette::overstage_glass(0xF2));
        assert_eq!(frame.corner_radius, CornerRadius::from(Radius::Surface));
        assert_eq!(frame.stroke.color, crate::design::palette::overstage_ring());
        assert_eq!(frame.inner_margin, Pad::Panel.all());
    }

    #[test]
    fn modal_dialog_preserves_the_large_glass_card_geometry_and_shadow() {
        let frame = modal_dialog();
        assert_eq!(frame.fill, crate::design::palette::current().panel);
        assert_eq!(frame.corner_radius, CornerRadius::from(Radius::Overlay));
        assert_eq!(
            frame.stroke,
            Stroke::new(1.0, crate::components::glass_ring())
        );
        assert_eq!(frame.inner_margin, Pad::Dialog.all());
        assert_eq!(
            frame.shadow,
            egui::epaint::Shadow {
                offset: [0, 18],
                blur: 48,
                spread: 0,
                color: Color32::from_black_alpha(180),
            }
        );
    }

    /// Frames for a modal test. `time` advances past the style's animation time because an
    /// `egui::Area` fades in from `last_became_visible_at`, and a context frozen at t=0 keeps
    /// every area invisible and untouchable forever — a harness that silently passes.
    fn modal_input(width: f32, height: f32) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::new(width, height),
            )),
            time: Some(TEST_TIME.with(|t| {
                let next = t.get() + 1.0 / 60.0;
                t.set(next);
                next
            })),
            ..Default::default()
        }
    }

    thread_local! {
        static TEST_TIME: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
    }

    /// `scrim_of`'s own test proves the DERIVATION is right for every palette. It does not
    /// prove the modal uses it. `modal_scrim()` is the one-line wrapper the UI actually
    /// calls — `scrim_of(current())` — and a counterfeit that returns `Color32::TRANSPARENT`
    /// from the wrapper leaves the derivation, and its test, completely intact.
    ///
    /// Planted, exactly one test in the whole suite went red, and it was
    /// `titlebar::tests::the_dirty_dot_paints_only_when_dirty_and_after_the_title` —
    /// a shape count in an unrelated module that happened to shift. Defence by accident is
    /// not defence: rewrite that titlebar test for its own good reasons and the modal
    /// quietly stops dimming, in every app, with the suite green.
    ///
    /// So this asserts what the user is owed: the modal paints a scrim over the whole
    /// screen, and that scrim is actually opaque enough to read as one.
    #[test]
    fn the_modal_actually_paints_an_opaque_scrim_over_the_whole_screen() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        const W: f32 = 800.0;
        const H: f32 = 600.0;
        let mut painted = egui::FullOutput::default();
        for _ in 0..20 {
            painted = ctx.run(modal_input(W, H), |ctx| {
                let _ = modal("scrim-probe", 300.0).show(ctx, |ui| {
                    ui.label("dialog body");
                });
            });
        }
        let expected = crate::design::palette::modal_scrim();
        assert!(
            expected.a() > 0x40,
            "the scrim ink must be substantially opaque, got alpha {:#x}",
            expected.a()
        );
        let covers = painted.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) => {
                rect.fill == expected
                    && rect.rect.width() >= W - 1.0
                    && rect.rect.height() >= H - 1.0
            }
            _ => false,
        });
        assert!(
            covers,
            "a screen-filling rect in the scrim ink {expected:?} must be painted under the dialog"
        );
    }

    /// The reason the component exists: a control behind an open modal must not be
    /// clickable. The scrim is a registered area, so it takes the click itself and the
    /// button underneath never fires — the failure every hand-rolled scrim risked.
    #[test]
    fn a_modal_blocks_the_control_behind_it_and_reports_the_scrim_click() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let behind = std::cell::Cell::new(egui::Rect::NOTHING);
        let clicked_behind = std::cell::Cell::new(false);
        let dismissed = std::cell::Cell::new(false);
        let body_ran = std::cell::Cell::new(false);

        let frame = |input: egui::RawInput| {
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let button = ui.button("behind the modal");
                    behind.set(button.rect);
                    if button.clicked() {
                        clicked_behind.set(true);
                    }
                });
                let layer = modal("test-modal", 300.0).show(ctx, |ui| {
                    body_ran.set(true);
                    ui.label("dialog body");
                });
                dismissed.set(layer.dismissed);
            });
        };

        // An egui area fades in over `style().animation_time`, and is not interactable while
        // it does. Settle first, so the assertions below are about the scrim and not about
        // an area that had not finished appearing.
        for _ in 0..20 {
            frame(modal_input(800.0, 600.0));
        }
        assert!(body_ran.get(), "the dialog body must run");
        assert!(!dismissed.get(), "an untouched modal is not dismissed");

        // Click the button behind the dialog. It sits at the top-left; the centered
        // dialog does not cover it, so only the scrim can be in the way.
        let target = behind.get().center();
        let button_event = |pressed: bool| egui::Event::PointerButton {
            pos: target,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut press = modal_input(800.0, 600.0);
        press.events = vec![egui::Event::PointerMoved(target), button_event(true)];
        frame(press);
        let mut release = modal_input(800.0, 600.0);
        release.events = vec![button_event(false)];
        frame(release);

        assert!(
            !clicked_behind.get(),
            "the scrim must consume a click aimed at the surface behind the dialog"
        );
        assert!(
            dismissed.get(),
            "a click on the scrim is a request to leave the modal"
        );
    }

    /// Escape is the other half of dismissal, and it is CONSUMED: two modals in one frame
    /// cannot both read the same key press as their own.
    #[test]
    fn escape_dismisses_one_modal_and_is_consumed_before_the_next_reads_it() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let first = std::cell::Cell::new(false);
        let second = std::cell::Cell::new(false);

        let mut input = modal_input(800.0, 600.0);
        input.events = vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let _ = ctx.run(input, |ctx| {
            first.set(
                modal("first", 300.0)
                    .show(ctx, |ui| ui.label("a"))
                    .dismissed,
            );
            second.set(
                modal("second", 300.0)
                    .show(ctx, |ui| ui.label("b"))
                    .dismissed,
            );
        });

        assert!(
            first.get(),
            "Escape dismisses the modal that reads it first"
        );
        assert!(
            !second.get(),
            "the key was consumed; a second modal must not also claim it"
        );
    }

    /// Opting out of Escape must also leave the key UNCONSUMED, or the dialog content that
    /// owns it — Preferences' shortcut capture — would never see the press it exists to read.
    #[test]
    fn a_modal_that_declines_escape_leaves_the_key_for_its_content() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let dismissed = std::cell::Cell::new(true);
        let seen_by_content = std::cell::Cell::new(false);

        let mut input = modal_input(800.0, 600.0);
        input.events = vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }];
        let _ = ctx.run(input, |ctx| {
            let layer = modal("capture", 300.0)
                .escape_dismisses(false)
                .show(ctx, |ui| ui.label("press a key"));
            dismissed.set(layer.dismissed);
            seen_by_content.set(ctx.input(|i| i.key_pressed(egui::Key::Escape)));
        });

        assert!(!dismissed.get(), "the modal declined the key");
        assert!(
            seen_by_content.get(),
            "and left it unconsumed for the content that owns it"
        );
    }

    /// The scrim is derived from the palette, not quoted: dark themes dim toward their own
    /// near-black ground, LIGHT still gets a real dim rather than a white wash, and a host
    /// palette's hue survives into its scrim — divergence one level above the mechanism.
    #[test]
    fn the_scrim_derives_from_each_palette_and_never_washes_out_a_light_theme() {
        let dark = crate::design::palette::scrim_of(&crate::design::palette::DARK);
        let light = crate::design::palette::scrim_of(&crate::design::palette::LIGHT);
        assert_eq!(dark.a(), light.a(), "one opacity for every theme");
        assert!(
            dark.r() < 0x20 && dark.g() < 0x20 && dark.b() < 0x20,
            "a dark theme dims toward its own near-black ground"
        );
        let light_ground = crate::design::palette::LIGHT.bg;
        assert!(
            u32::from(light.r()) + u32::from(light.g()) + u32::from(light.b())
                < (u32::from(light_ground.r())
                    + u32::from(light_ground.g())
                    + u32::from(light_ground.b()))
                    / 2,
            "LIGHT must dim, not wash: the scrim is far darker than the ground it covers"
        );

        // A host palette with its own hue keeps that hue in its scrim.
        let indigo = crate::design::palette::Palette {
            bg: Color32::from_rgb(0x14, 0x12, 0x2c),
            ..crate::design::palette::DARK
        };
        let scrim = crate::design::palette::scrim_of(&indigo);
        assert!(
            scrim.b() > scrim.r(),
            "a host's ground hue carries into its scrim"
        );
    }

    #[test]
    fn notification_toast_changes_only_its_semantic_fill_and_ring() {
        let palette = crate::design::palette::current();
        let info = notification_toast(false);
        let error = notification_toast(true);

        assert_eq!(info.fill, palette.panel);
        assert_eq!(
            info.stroke,
            Stroke::new(1.0, crate::components::glass_ring())
        );
        assert_eq!(error.fill, palette.danger_wash);
        assert_eq!(error.stroke, Stroke::new(1.0, palette.danger_edge));
        for frame in [info, error] {
            assert_eq!(frame.corner_radius, CornerRadius::from(Radius::Surface));
            assert_eq!(frame.inner_margin, Pad::by(Pad::Panel, Pad::Snug));
            assert_eq!(
                frame.shadow,
                egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 18,
                    spread: 0,
                    color: Color32::from_black_alpha(120),
                }
            );
        }
    }

    #[test]
    fn new_project_form_uses_the_shared_panel_fill_and_its_own_padding() {
        let project = new_project_form();
        let palette = crate::design::palette::current();

        assert_eq!(project.fill, palette.panel);
        assert_eq!(project.corner_radius, CornerRadius::from(Radius::Surface));
        assert_eq!(
            project.stroke,
            Stroke::new(1.0, crate::components::glass_ring())
        );
        assert_eq!(project.inner_margin, Margin::same(14));
    }

    #[test]
    fn raised_surfaces_in_one_column_share_one_right_edge() {
        // The reason this function exists: a bare raised_panel shrink-wraps, so
        // two cards with different content end at different x and the page
        // reads ragged. Mounted as surfaces, a sparse card and a fuller card
        // in the same column must come out the same width — the sparse one
        // grows to the column instead of hugging its one label.
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut widths = (0.0_f32, 0.0_f32);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical(|ui| {
                    ui.set_max_width(400.0);
                    let sparse = raised_surface(ui, |ui| {
                        ui.label("x");
                    });
                    let fuller = raised_surface(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("left half");
                            ui.label("right half");
                        });
                    });
                    widths = (sparse.response.rect.width(), fuller.response.rect.width());
                });
            });
        });
        assert!(
            widths.0 >= 399.0,
            "the sparse card fills its column: {}",
            widths.0
        );
        assert!(
            (widths.0 - widths.1).abs() < 0.5,
            "cards in one column must align: {} vs {}",
            widths.0,
            widths.1
        );
    }

    #[test]
    fn raised_panel_uses_the_dashboard_surface_and_compact_vertical_padding() {
        let palette = crate::design::palette::current();
        let frame = raised_panel();
        assert_eq!(frame.fill, palette.panel);
        assert_eq!(frame.stroke, Stroke::new(1.0, palette.edge));
        assert_eq!(frame.corner_radius, CornerRadius::from(Radius::Surface));
        assert_eq!(frame.inner_margin, Pad::by(Pad::Card, Pad::Panel));
    }

    /// The mirror of the case above: when the FIRST panel is the taller one, the second
    /// grows to meet it. Equalizing is symmetric, and only the short side ever moves —
    /// otherwise a pair would jitter depending on which column happened to be authored
    /// first.
    #[test]
    fn equalizing_grows_whichever_peer_is_shorter() {
        egui::__run_test_ui(|ui| {
            ui.columns(2, |columns| {
                let mut first = raised_panel().begin(&mut columns[0]);
                first.content_ui.set_min_height(180.0);
                let mut second = raised_panel().begin(&mut columns[1]);
                second.content_ui.set_min_height(120.0);
                assert!(equalize_close_peer_heights(&mut first, &mut second));
                let first_rect = first.end(&mut columns[0]).rect;
                let second_rect = second.end(&mut columns[1]).rect;
                assert_eq!(
                    first_rect.height(),
                    second_rect.height(),
                    "the shorter SECOND panel must have grown to the first"
                );
            });
        });
    }

    /// The left edge separator continues the nav/content boundary downward when the nav
    /// panel's own full-height line has been suppressed. It paints exactly one vertical
    /// hairline at the left of whatever lane it is given.
    #[test]
    fn the_left_edge_separator_paints_one_hairline_down_its_lane() {
        let ctx = egui::Context::default();
        let bare = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |_ui| {});
        });
        let painted = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| left_edge_separator(ui));
        });
        assert_eq!(
            painted.shapes.len(),
            bare.shapes.len() + 1,
            "exactly one shape — the hairline — is added"
        );
    }

    /// The count-only test above cannot tell `rect.left()` from `rect.right()` — a
    /// counterfeit that draws the same single hairline on the WRONG side of the lane (or
    /// in the wrong colour, or only halfway down) still adds exactly one shape and would
    /// pass it. `dashboard_ui.rs` relies on this line landing exactly at the nav/content
    /// seam, so this test reads the painted `LineSegment` back and pins its actual
    /// geometry: pinned to the lane's left edge, spanning the lane's full y-range, in the
    /// palette's `edge` stroke.
    #[test]
    fn the_left_edge_separator_hairline_is_pinned_to_the_left_edge_in_the_edge_stroke() {
        let ctx = egui::Context::default();
        let mut lane_rect = None;
        let painted = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                lane_rect = Some(ui.max_rect());
                left_edge_separator(ui);
            });
        });
        let rect = lane_rect.expect("the central panel must report the lane it painted into");

        let lines: Vec<(egui::Pos2, egui::Pos2, Stroke)> = painted
            .shapes
            .iter()
            .filter_map(|clipped| match clipped.shape {
                egui::Shape::LineSegment { points, stroke } => Some((points[0], points[1], stroke)),
                _ => None,
            })
            .collect();
        assert_eq!(
            lines.len(),
            1,
            "expected exactly one line segment shape, found {lines:?}"
        );
        let (start, end, stroke) = lines[0];

        // Pinned to the LEFT edge — a hairline drawn at rect.right() (or anywhere else on
        // the x axis) must fail here even though it is still "one shape".
        assert_eq!(
            start.x,
            rect.left(),
            "the hairline's x must sit at the lane's left edge, not drift elsewhere"
        );
        assert_eq!(
            end.x,
            rect.left(),
            "both endpoints of the hairline share the left-edge x"
        );
        // Vertical, spanning the full lane height — not a stub or an off-axis stroke.
        assert_eq!(start.x, end.x, "the hairline must be vertical");
        assert_eq!(
            (start.y.min(end.y), start.y.max(end.y)),
            (rect.y_range().min, rect.y_range().max),
            "the hairline must span the lane's full y-range top to bottom"
        );
        assert_eq!(
            stroke,
            Stroke::new(1.0, crate::design::palette::current().edge),
            "the hairline must carry the palette's edge stroke, not an arbitrary colour or width"
        );
    }

    /// The fleet row keeps the raised surface exactly and differs only in vertical padding.
    /// Asserting the whole frame — not just the margin — is what stops it drifting into a
    /// second, subtly different panel look the day someone retunes `raised_panel`.
    #[test]
    fn fleet_machine_panel_is_the_raised_surface_with_hairline_leading() {
        let raised = raised_panel();
        let fleet = fleet_machine_panel();
        assert_eq!(fleet.fill, raised.fill);
        assert_eq!(fleet.stroke, raised.stroke);
        assert_eq!(fleet.corner_radius, raised.corner_radius);
        assert_eq!(fleet.inner_margin, Margin::symmetric(14, 2));
    }

    #[test]
    fn close_peer_panels_equalize_outer_height_but_distant_panels_do_not() {
        egui::__run_test_ui(|ui| {
            ui.columns(2, |columns| {
                let mut first = raised_panel().begin(&mut columns[0]);
                first.content_ui.set_min_height(120.0);
                let mut second = raised_panel().begin(&mut columns[1]);
                second.content_ui.set_min_height(180.0);
                assert!(equalize_close_peer_heights(&mut first, &mut second));
                let first_rect = first.end(&mut columns[0]).rect;
                let second_rect = second.end(&mut columns[1]).rect;
                assert_eq!(first_rect.height(), second_rect.height());
            });
        });

        egui::__run_test_ui(|ui| {
            ui.columns(2, |columns| {
                let mut first = raised_panel().begin(&mut columns[0]);
                first.content_ui.set_min_height(40.0);
                let mut second = raised_panel().begin(&mut columns[1]);
                second.content_ui.set_min_height(180.0);
                assert!(!equalize_close_peer_heights(&mut first, &mut second));
                let first_rect = first.end(&mut columns[0]).rect;
                let second_rect = second.end(&mut columns[1]).rect;
                assert_ne!(first_rect.height(), second_rect.height());
            });
        });
    }

    #[test]
    fn editor_well_and_compact_editor_well_carry_distinct_geometry() {
        let palette = crate::design::palette::current();
        let well = editor_well();
        assert_eq!(well.fill, palette.well);
        assert_eq!(well.stroke.color, palette.edge);
        assert_eq!(well.corner_radius, CornerRadius::from(Radius::Surface));
        assert_eq!(well.inner_margin, Pad::Card.all());

        let compact = compact_editor_well();
        assert_eq!(compact.fill, palette.well);
        assert_eq!(compact.stroke.color, palette.edge);
        assert_eq!(compact.corner_radius, CornerRadius::from(Radius::Surface));
        assert_eq!(compact.inner_margin, Pad::by(Pad::Snug, Pad::Tight));
        assert!(
            well.inner_margin.left > compact.inner_margin.left,
            "the full-width well must pad wider than the compact one"
        );
    }

    #[test]
    fn command_field_well_preserves_the_modal_input_recipe() {
        let palette = crate::design::palette::current();
        let frame = command_field_well();
        assert_eq!(frame.fill, palette.well);
        assert_eq!(frame.stroke, Stroke::new(1.0, palette.edge));
        assert_eq!(frame.corner_radius, CornerRadius::from(Radius::Surface));
        assert_eq!(frame.inner_margin, Pad::by(Pad::Panel, Pad::Snug));
    }

    #[test]
    fn caution_well_uses_the_warning_edge_without_changing_compact_notice_geometry() {
        let palette = crate::design::palette::current();
        let frame = caution_well();
        assert_eq!(frame.fill, palette.well);
        assert_eq!(frame.stroke, Stroke::new(1.0, palette.warn));
        assert_eq!(frame.corner_radius, CornerRadius::from(Radius::Surface));
        assert_eq!(frame.inner_margin, Pad::Panel.all());
    }

    #[test]
    fn danger_well_uses_the_danger_wash_and_edge_with_compact_notice_geometry() {
        let palette = crate::design::palette::current();
        let frame = danger_well();
        assert_eq!(frame.fill, palette.danger_wash);
        assert_eq!(frame.stroke, Stroke::new(1.0, palette.danger_edge));
        assert_eq!(frame.corner_radius, CornerRadius::from(Radius::Surface));
        assert_eq!(frame.inner_margin, Pad::Panel.all());
    }

    #[test]
    fn medal_detail_pill_derives_fill_and_stroke_from_the_passed_colour() {
        let color = Color32::from_rgb(0x11, 0x22, 0x33);
        let frame = medal_detail_pill(color);
        assert_eq!(frame.fill, color.gamma_multiply(0.18));
        assert_eq!(frame.stroke, Stroke::new(1.0, color.gamma_multiply(0.7)));
        assert_eq!(frame.corner_radius, CornerRadius::from(Radius::Surface));
        assert_eq!(frame.inner_margin, Pad::by(Pad::Snug, Pad::Tight));
        // A different caller colour must still land on the same geometry — only the
        // colour-derived fill/stroke are allowed to move.
        let other = medal_detail_pill(Color32::from_rgb(0x99, 0x00, 0x44));
        assert_eq!(other.corner_radius, frame.corner_radius);
        assert_eq!(other.inner_margin, frame.inner_margin);
        assert_ne!(other.fill, frame.fill);
    }

    #[test]
    fn campaign_medal_threshold_pill_preserves_both_states_and_one_geometry() {
        let color = Color32::from_rgb(0xb8, 0x73, 0x33);
        let palette = crate::design::palette::current();
        let (idle, idle_text) = campaign_medal_threshold_pill(color, false);
        let (lit, lit_text) = campaign_medal_threshold_pill(color, true);

        assert_eq!(idle.fill, palette.panel);
        assert_eq!(idle.stroke, Stroke::new(1.0, palette.edge));
        assert_eq!(idle_text, palette.fg_faint);
        assert_eq!(lit.fill, color.gamma_multiply(0.28));
        assert_eq!(lit.stroke, Stroke::new(1.0, color));
        assert_eq!(lit_text, color);
        for frame in [idle, lit] {
            assert_eq!(frame.corner_radius, CornerRadius::from(Radius::Surface));
            assert_eq!(frame.inner_margin, Pad::by(Pad::Panel, Pad::Tight));
        }
    }

    #[test]
    fn overstage_flyout_panel_and_instrument_card_share_glass_and_ring_but_not_radius() {
        let flyout = overstage_flyout_panel();
        assert_eq!(flyout.fill, crate::design::palette::overstage_glass(0xF0));
        assert_eq!(
            flyout.stroke.color,
            crate::design::palette::overstage_ring()
        );
        assert_eq!(flyout.corner_radius, CornerRadius::from(Radius::Surface));
        assert_eq!(flyout.inner_margin, Margin::same(10));

        let instrument = overstage_instrument_card();
        assert_eq!(
            instrument.fill,
            crate::design::palette::overstage_glass(0xF0)
        );
        assert_eq!(
            instrument.stroke.color,
            crate::design::palette::overstage_ring()
        );
        assert_eq!(
            instrument.corner_radius,
            CornerRadius::from(Radius::Surface)
        );
        assert_eq!(instrument.inner_margin, Margin::same(10));
        // One surface class (owner, 2026-08-18): flyout and instrument share the corner.
        assert_eq!(flyout.corner_radius, instrument.corner_radius);
    }

    #[test]
    fn help_sheet_uses_the_densest_glass_and_dialog_scale_padding() {
        let frame = help_sheet();
        assert_eq!(frame.fill, crate::design::palette::overstage_glass(0xF6));
        assert_eq!(frame.stroke.color, crate::design::palette::overstage_ring());
        assert_eq!(frame.corner_radius, CornerRadius::from(Radius::Surface));
        assert_eq!(frame.inner_margin, Margin::same(18));
        assert_ne!(frame.fill, overstage_flyout_panel().fill);
    }

    #[test]
    fn nav_panel_narrows_when_collapsed_and_keeps_its_fixed_ground() {
        let palette = crate::design::palette::current();
        let open = nav_panel(false);
        let collapsed = nav_panel(true);
        assert_eq!(open.fill, palette.well);
        assert_eq!(collapsed.fill, open.fill);
        assert_eq!(open.inner_margin.left, Pad::Dialog.pt());
        assert_eq!(open.inner_margin.right, Pad::Card.pt());
        assert_eq!(collapsed.inner_margin.left, 7);
        assert_eq!(collapsed.inner_margin.right, 7);
        assert_eq!(open.inner_margin.bottom, 18);
        assert_eq!(collapsed.inner_margin.bottom, 18);
    }

    /// `top` is the one field in `nav_panel` with real branch logic — taller on macOS to
    /// clear the in-app brand header that only that platform draws — and the test above
    /// never touches it. A hardcoded `top: 8` still compiles, still narrows on collapse,
    /// and still passes every assertion above while silently breaking macOS (the nav
    /// rail's content would sit under the header instead of clearing it). Assert `.top`
    /// against the same `cfg!(target_os = "macos")` the source branches on, for BOTH
    /// collapsed states, so this is right on every platform it runs on and still fails
    /// the day the branch is flattened to one constant.
    #[test]
    fn nav_panel_top_margin_clears_the_macos_brand_header() {
        let expected_top = if cfg!(target_os = "macos") { 22 } else { 8 };
        assert_eq!(nav_panel(false).inner_margin.top, expected_top);
        assert_eq!(
            nav_panel(true).inner_margin.top,
            expected_top,
            "top must not change with collapse — only left/right narrow"
        );
    }

    #[test]
    fn campaign_card_frame_is_one_step_larger_than_the_modal_dialog() {
        let frame = campaign_card_frame();
        assert_eq!(frame.fill, crate::design::palette::current().panel);
        assert_eq!(
            frame.stroke,
            Stroke::new(1.0, crate::components::glass_ring())
        );
        assert_eq!(frame.corner_radius, CornerRadius::from(Radius::Overlay));
        assert_eq!(frame.inner_margin, Margin::same(30));
        assert_eq!(
            frame.shadow,
            egui::epaint::Shadow {
                offset: [0, 24],
                blur: 64,
                spread: 0,
                color: Color32::from_black_alpha(200),
            }
        );
        let modal = modal_dialog();
        assert_eq!(modal.corner_radius, CornerRadius::from(Radius::Overlay));
        // One overlay class (owner, 2026-08-18): campaign card and modal share the corner.
        assert_eq!(frame.corner_radius, modal.corner_radius);
        assert!(
            frame.inner_margin.left > modal.inner_margin.left,
            "the full-screen campaign card must pad wider than a centred modal"
        );
    }
}
