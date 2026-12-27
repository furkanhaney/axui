// What of `fields.rs` is drawn with egui; `drawn.rs` includes it.
// The kit's text-input shells — [`search_field`] (magnifier + clear affordance) and the
// plain capsule pair [`text_field`] / [`password_field`] over one shared implementation —
// split from `controls.rs` when `password_field` pushed it over the 1000-line ceiling
// (2026-08-19). Same module: this file is `include!`d by `controls.rs`, the same shape
// `kit.rs` uses for `kit_navigation_controls.rs`.

/// A capsule search input with a placeholder and a clear affordance.
///
/// The clear button carries its own accessible name because both are announced, and
/// "Search" twice tells a listener nothing about which control they are on.
pub fn search_field(
    ui: &mut egui::Ui,
    query: &mut String,
    width: f32,
    accessible_label: crate::components::labels::A11y<'_>,
    clear_label: crate::components::labels::ClearLabel<'_>,
    // Shown in place of the empty field: an empty search bar reads as an unfinished control
    // rather than an invitation, and the placeholder is what says it is ready.
    placeholder: crate::components::labels::Placeholder<'_>,
) -> egui::Response {
    let size = SearchSize::BAND;
    search_field_sized(ui, query, width, size, accessible_label, clear_label, placeholder)
}

/// [`search_field`] of either size.
pub(crate) fn search_field_sized(
    ui: &mut egui::Ui,
    query: &mut String,
    width: f32,
    size: SearchSize,
    accessible_label: crate::components::labels::A11y<'_>,
    clear_label: crate::components::labels::ClearLabel<'_>,
    placeholder: crate::components::labels::Placeholder<'_>,
) -> egui::Response {
    // Unwrapped once here; the body below is unchanged.
    let (accessible_label, clear_label, placeholder) =
        (accessible_label.0, clear_label.0, placeholder.0);

    let (rect, shell) = ui.allocate_exact_size(Vec2::new(width.max(0.0), size.height), Sense::hover());
    let pal = crate::design::palette::current();
    ui.painter()
        .rect_filled(rect, crate::design::geometry::pill(size.height), pal.panel);

    let clear_w = if query.is_empty() { 0.0 } else { size.clear };
    let editor_left = rect.left() + size.left + size.icon + size.gap;
    let editor_right = (rect.right() - size.right - clear_w).max(editor_left);
    // The editor lane is the capsule's FULL height and the text centers inside it
    // explicitly. A shaved lane plus a fixed top margin anchored the galley to the lane's
    // top, which left the text riding visibly low in the capsule and let descenders clip
    // against the lane's bottom (owner crop, 2026-08-18: "Text in textbox not centered
    // vertically. Same for search").
    let editor_rect = Rect::from_min_max(
        Pos2::new(editor_left, rect.top()),
        Pos2::new(editor_right, rect.bottom()),
    );
    let mut edit = crate::text::controls::single_line(
        &mut inside(ui, rect),
        query,
        editor_rect,
        size.token,
        crate::components::labels::A11y(accessible_label),
        placeholder,
        false,
    );

    let active = edit.has_focus();
    let hovered = shell.hovered() || edit.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }
    // A focus ring is semantic; hover remains a restrained neutral tone.
    ui.painter().rect_stroke(
        rect,
        crate::design::geometry::pill(size.height),
        Stroke::new(1.0, if hovered { pal.hover_edge() } else { pal.edge }),
        egui::StrokeKind::Inside,
    );
    crate::components::focus_ring_at(
        ui.painter(),
        rect,
        active,
        crate::design::geometry::pill(size.height),
    );
    crate::design::icons::draw_icon(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.left() + size.left + size.icon * 0.5, rect.center().y),
            Vec2::splat(size.icon),
        ),
        crate::design::icons::Icon::Search,
        if active {
            crate::design::palette::accent()
        } else {
            pal.fg_faint
        },
    );

    if !query.is_empty() {
        let clear_rect = Rect::from_center_size(
            Pos2::new(rect.right() - size.right - size.clear * 0.5, rect.center().y),
            Vec2::new(size.clear, size.height - 6.0),
        );
        let clear = ui.interact(clear_rect, shell.id.with("clear"), Sense::click());
        let clear_t = crate::components::hover_t(ui, &clear);
        if clear_t > 0.0 {
            ui.painter().rect_filled(
                clear_rect,
                crate::design::geometry::Radius::Inset,
                pal.edge.gamma_multiply(clear_t),
            );
        }
        let stroke = Stroke::new(1.5, pal.fg_dim);
        let c = clear_rect.center();
        ui.painter()
            .line_segment([c + Vec2::new(-3.5, -3.5), c + Vec2::new(3.5, 3.5)], stroke);
        ui.painter()
            .line_segment([c + Vec2::new(3.5, -3.5), c + Vec2::new(-3.5, 3.5)], stroke);
        crate::components::focus_ring(ui.painter(), &clear, crate::design::geometry::Radius::Inset);
        a11y_label(&clear, clear_label);
        let clear = crate::components::tooltip(clear, clear_label);
        if clear.clicked() {
            query.clear();
            edit.mark_changed();
            edit.request_focus();
        }
    }
    // Callers that attach chrome beneath the field need the WHOLE capsule geometry, while the
    // response's id/focus/interaction still belong to the text editor inside it.
    let mut response = edit;
    response.rect = rect;
    response
}

/// A plain single-line text input in the band's capsule grammar: [`search_field`]'s shell —
/// the same 30-point height, fill, and focus ring — without the magnifier or the clear
/// affordance. This is the form field that can sit beside 30-point controls without
/// breaking the control line: the New-project form's bare `TextEdit` (hairline padding,
/// stock well) next to stock egui buttons was three grammars on one row (owner crop,
/// 2026-08-18: "text with tiny padding that looks bad").
pub fn text_field(
    ui: &mut egui::Ui,
    text: &mut String,
    width: f32,
    accessible_label: crate::components::labels::A11y<'_>,
    placeholder: crate::components::labels::Placeholder<'_>,
) -> egui::Response {
    // Unwrapped once here; the body below is unchanged.
    let (accessible_label, placeholder) = (accessible_label.0, placeholder.0);
    capsule_text_input(
        ui,
        text,
        width,
        accessible_label,
        placeholder,
        Secrecy::None,
        Token::Body,
    )
}

/// [`text_field`] with the characters masked — same capsule shell, same focus ring, so a
/// credential row keeps one control grammar instead of dropping to a stock `TextEdit` for
/// the one field that happens to be secret (owner crop, 2026-08-19: "Ugly textbox next to
/// beautiful search box"). No copy of the text is kept between frames, so there is no undo.
pub fn password_field(
    ui: &mut egui::Ui,
    text: &mut String,
    width: f32,
    accessible_label: crate::components::labels::A11y<'_>,
    placeholder: crate::components::labels::Placeholder<'_>,
) -> egui::Response {
    // Unwrapped once here; the body below is unchanged.
    let (accessible_label, placeholder) = (accessible_label.0, placeholder.0);
    capsule_text_input(
        ui,
        text,
        width,
        accessible_label,
        placeholder,
        Secrecy::Masked,
        Token::Body,
    )
}

/// A single-line code or identifier value, with the shared capsule geometry and
/// keyboard behavior. Enter finishes editing; Tab moves focus instead of inserting code.
pub fn monospace_field(
    ui: &mut egui::Ui,
    text: &mut String,
    width: f32,
    accessible_label: crate::components::labels::A11y<'_>,
    placeholder: crate::components::labels::Placeholder<'_>,
) -> egui::Response {
    capsule_text_input(
        ui,
        text,
        width,
        accessible_label.0,
        placeholder.0,
        Secrecy::None,
        Token::Mono,
    )
}

/// [`monospace_field`] for a secret shown as it is, such as a password being
/// edited: like [`password_field`] it keeps no copy of the text to undo with.
#[cfg(feature = "app")]
pub(crate) fn revealed_field(
    ui: &mut egui::Ui,
    text: &mut String,
    width: f32,
    accessible_label: crate::components::labels::A11y<'_>,
    placeholder: crate::components::labels::Placeholder<'_>,
) -> egui::Response {
    let (name, hint) = (accessible_label.0, placeholder.0);
    capsule_text_input(ui, text, width, name, hint, Secrecy::Revealed, Token::Mono)
}

/// Room for the editor in a capsule that has its place already. It leaves the
/// layout alone: a second advance would put the next part beside the lane, not
/// the capsule, and take a wrapped line for a new one, as low as the capsule.
pub(super) fn inside(ui: &mut egui::Ui, capsule: Rect) -> egui::Ui {
    ui.new_child(egui::UiBuilder::new().max_rect(capsule))
}

pub(super) fn capsule_text_input(
    ui: &mut egui::Ui,
    text: &mut String,
    width: f32,
    accessible_label: &str,
    placeholder: &str,
    secrecy: Secrecy,
    typography: Token,
) -> egui::Response {
    const HEIGHT: f32 = BAND_CONTROL_H;
    const PAD: f32 = 12.0;
    let (rect, shell) = ui.allocate_exact_size(Vec2::new(width.max(0.0), HEIGHT), Sense::hover());
    let pal = crate::design::palette::current();
    ui.painter()
        .rect_filled(rect, crate::design::geometry::pill(HEIGHT), pal.panel);
    // Full-height lane + explicit centering, exactly as on [`search_field`] — a shaved
    // lane with a top margin pinned the galley high in the lane and low in the capsule.
    let editor_rect = Rect::from_min_max(
        Pos2::new(rect.left() + PAD, rect.top()),
        Pos2::new((rect.right() - PAD).max(rect.left() + PAD), rect.bottom()),
    );
    let name = crate::components::labels::A11y(accessible_label);
    let lane = &mut inside(ui, rect);
    let edit = if secrecy == Secrecy::Revealed {
        crate::text::controls::revealed_line(lane, text, editor_rect, typography, name, placeholder)
    } else {
        let masked = secrecy == Secrecy::Masked;
        crate::text::controls::single_line(
            lane,
            text,
            editor_rect,
            typography,
            name,
            placeholder,
            masked,
        )
    };
    let active = edit.has_focus();
    if shell.hovered() || edit.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }
    // The same correction `search_field` makes, and for the same reason: the response has to
    // describe the capsule, because the capsule is what was allocated and what is painted.
    // This function is documented as that one's shell without the magnifier, and it had
    // everything except this — so it returned the editor lane, 12 pt narrower on each side
    // than the control, and a caller measuring the field it just placed was told a rect
    // 24 pt short of the ring it can see.
    // The focus ring is semantic, exactly as on the search field; hover stays neutral.
    ui.painter().rect_stroke(
        rect,
        crate::design::geometry::pill(HEIGHT),
        Stroke::new(
            1.0,
            if shell.hovered() || edit.hovered() {
                pal.hover_edge()
            } else {
                pal.edge
            },
        ),
        egui::StrokeKind::Inside,
    );
    crate::components::focus_ring_at(
        ui.painter(),
        rect,
        active,
        crate::design::geometry::pill(HEIGHT),
    );
    let mut response = edit;
    response.rect = rect;
    response
}

/// A named source-code editor in the kit's inset editor well.
///
/// Monospace, literal tabs and multiline editing belong to this role; the caller
/// supplies the source and minimum visible line count. Text stays within the
/// well's width; a host can scroll a longer source. The returned response belongs to
/// the editor; the independent text core owns selection, edits and undo.
pub fn code_field(
    ui: &mut egui::Ui,
    source: &mut String,
    width: f32,
    rows: usize,
    accessible_label: crate::components::labels::A11y<'_>,
) -> egui::Response {
    ui.scope(|ui| {
        ui.set_max_width(width.min(ui.available_width()).max(0.0));
        let field = crate::components::panel::editor_well().show(ui, |ui| {
            crate::text::controls::code_editor(
                ui,
                source,
                Vec2::new(
                    ui.available_width(),
                    rows.max(1) as f32 * Token::Mono.spec().line_height,
                ),
                accessible_label,
            )
        });
        crate::components::focus_ring(
            ui.painter(),
            &field.inner,
            crate::design::geometry::Radius::Inset,
        );
        field.inner
    })
    .inner
}

/// A paragraph editor with Body typography, a placeholder and normal focus traversal.
/// Enter inserts a line break; Tab advances focus. The shared well owns its focus rim.
pub fn prose_field(
    ui: &mut egui::Ui,
    text: &mut String,
    width: f32,
    rows: usize,
    accessible_label: crate::components::labels::A11y<'_>,
    placeholder: crate::components::labels::Placeholder<'_>,
) -> egui::Response {
    prose_field_with(
        ui,
        text,
        (width, rows),
        accessible_label,
        placeholder,
        false,
    )
}

/// [`prose_field`] in which Tab may be typed.
pub(crate) fn prose_field_with(
    ui: &mut egui::Ui,
    text: &mut String,
    (width, rows): (f32, usize),
    accessible_label: crate::components::labels::A11y<'_>,
    placeholder: crate::components::labels::Placeholder<'_>,
    tabs: bool,
) -> egui::Response {
    ui.scope(|ui| {
        ui.set_max_width(width.min(ui.available_width()).max(0.0));
        let field = crate::components::panel::editor_well().show(ui, |ui| {
            crate::text::controls::prose_editor(
                ui,
                text,
                Vec2::new(
                    ui.available_width(),
                    rows.max(1) as f32 * Token::Body.spec().line_height,
                ),
                accessible_label,
                placeholder.0,
                tabs,
            )
        });
        crate::components::focus_ring(
            ui.painter(),
            &field.inner,
            crate::design::geometry::Radius::Inset,
        );
        field.inner
    })
    .inner
}

/// Edit a title inside space its card or section has already reserved.
///
/// This transparent field follows the title's hierarchy (`CardTitle` or
/// `SectionTitle`) and never advances the parent layout cursor. Its native
/// response exposes `changed` and `lost_focus` for the host's persistence rule.
pub fn title_field_at(
    ui: &mut egui::Ui,
    rect: Rect,
    title: &mut String,
    typography: Token,
    accessible_label: crate::components::labels::A11y<'_>,
) -> egui::Response {
    let mut lane = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    crate::text::controls::single_line(
        &mut lane,
        title,
        rect,
        typography,
        accessible_label,
        "",
        false,
    )
}
/// How a field treats what is typed in it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Secrecy {
    None,
    /// Shown, but no copy of it is kept.
    #[cfg_attr(not(feature = "app"), allow(dead_code))]
    Revealed,
    Masked,
}
