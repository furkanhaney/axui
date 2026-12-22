//! The product-owned title bar — one strip for every kit app that turns system decorations
//! off (Wayland's fallback frame is a blank slab): it takes over window drag,
//! double-click-to-maximize, and the three window controls, and it names the window.
//!
//! Extracted from Text's copy (the smallest of four: text, melody, system-monitor, files —
//! step 3 of the roof's unification plan) and reproduces it to the pixel on the kit's theme.
//! What the other three added is expressed as slot CONTENT, never as an option on the bar:
//! text's dirty dot is `dirty`, a sibling's own glyph is
//! [`Mark::Icon`] or [`Mark::Custom`], files' lab flask and page tabs are a [`trailing`]
//! slot with a declared width, and tabs beside the title go in `leading`.
//!
//! The bar is CLAMPED to its own width. Everything left of the window controls lays out
//! left to right from the wordmark, and a menu row neither wraps nor clips, so at phone
//! width Files and the Store were both photographed with File/View/Help running under the
//! window controls. The menus collapse instead ([`crate::components::menu::bar`], and
//! [`crate::components::menu::width_in`] for what the slots after them lay out from).
//!
//! Every viewport command the four copies sent is still sent here — the bar acts, then
//! reports which control was hit in [`TitlebarResponse`] so an app can also react (a close
//! guard, a settle-before-minimize). Geometry lives in the named constants below; ink comes
//! from the palette; type from the tokens. No consumer writes a literal.
//!
//! [`trailing`]: Titlebar::trailing

use egui::{Align2, Color32, Painter, Pos2, Rect, Sense, Stroke, Vec2};

use crate::design::geometry::Radius;
use crate::design::icons::{draw_icon, Icon};
use crate::design::palette::Palette;
use crate::design::typography::Token;

mod layout;
pub use layout::LayoutState;

/// The bar's height. Apps that size a window or a harness shot against the chrome read
/// this rather than restating it.
pub const HEIGHT: f32 = 32.0;
/// Width of one window control (minimize, maximize-restore, close); three sit flush right.
pub const WINDOW_CONTROL_W: f32 = 36.0;
/// Width of the three window controls together — the right edge of everything else.
#[cfg(not(target_arch = "wasm32"))]
pub const WINDOW_CONTROLS_W: f32 = WINDOW_CONTROL_W * 3.0;
/// In a browser there is no window to minimize or maximize: one control, Close, which
/// leaves the app for the page above it (`../`, the family's home). Same right edge rule.
#[cfg(target_arch = "wasm32")]
pub const WINDOW_CONTROLS_W: f32 = WINDOW_CONTROL_W;

/// The app mark: a square of this side, centred `MARK_CENTER_X` in from the left edge.
const MARK_SIZE: f32 = 18.0;
const MARK_CENTER_X: f32 = 24.0;
/// Mark → title.
const TITLE_GAP: f32 = 9.0;
/// Wordmark → the first menu chip. This is wider than the ordinary band gap:
/// it separates identity from controls, and a chip's own padding eats into it.
const MENU_GAP: f32 = 12.0;
/// Menus → the first page tab, and the tab row's vertical inset in the bar.
const TAB_GAP: f32 = 10.0;
const TAB_INSET: f32 = 10.0;
/// A segmented tab's padding plus the row's gap, for laying out what follows.
const TAB_PAD: f32 = 28.0;
const BAND_GAP: f32 = 10.0;
const DIRTY_GAP: f32 = 5.0;
/// What the dirty state paints: one dot in the accent, no word.
const DIRTY_DOT: &str = "●";
const SEARCH_MAX_W: f32 = 460.0;
const SEARCH_MIN_W: f32 = 120.0;
const SEARCH_INSET_Y: f32 = 4.0;

/// What sits in the mark square at the left of the bar.
#[derive(Default)]
pub enum Mark<'a> {
    /// The Rasat observation mark — the family default, painted by [`draw_rasat_mark`].
    #[default]
    Rasat,
    /// One of the kit's icons in the accent (Text's type-tool "T", Melody's audio glyph).
    Icon(Icon),
    /// An app's own drawing, handed the mark's rect and the live palette (Files' folder).
    Custom(&'a dyn Fn(&Painter, Rect, &Palette)),
}

/// What fills a slot: paints and interacts inside the rect the bar hands it.
pub type SlotContent<'a> = &'a mut dyn FnMut(&mut egui::Ui, Rect);

/// A slot of declared width at the right end of the bar, just left of the window controls.
/// The width is declared, not measured, so the drag region can stop exactly where the
/// slot's controls begin: a control that also starts a window drag is a control that
/// cannot be clicked. The content closure receives the slot's rect.
pub struct Slot<'a> {
    /// How much of the bar the slot owns, in points, measured from the controls' left edge.
    pub width: f32,
    /// Paints and interacts inside the slot's rect.
    pub content: SlotContent<'a>,
}

/// An app-owned search field carried by the shared title bar. The value is owned
/// for one frame so the runner can gather it through [`crate::app::runtime::KitApp`]
/// without holding an immutable borrow of the app while delivering edits back.
pub struct Search<'a> {
    pub value: String,
    pub a11y: &'a str,
    /// Request keyboard focus on the next false-to-true edge (for example after Ctrl+F).
    ///
    /// The title bar consumes a retained request once. This lets an app keep the flag set
    /// until it next processes input without reclaiming focus after a person has used Tab,
    /// Shift+Tab, or Escape. Set it false for one rendered frame before requesting focus
    /// again.
    pub focus: bool,
}

/// A changed or submitted title-bar search value.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchResponse {
    pub hit: Option<crate::components::search::Hit>,
    pub value: String,
    pub submitted: bool,
}

/// An open desktop window offered by the shared app switcher.
pub struct OpenApp<'a> {
    pub id: u64,
    pub label: &'a str,
    pub current: bool,
    pub icon: AppIcon,
    pub window_title: &'a str,
}

/// A native application icon, with a semantic vector fallback.
#[derive(Clone, Copy)]
pub enum AppIcon {
    Texture(egui::TextureId),
    Vector(Icon),
}

/// The host's asynchronous window list. The title bar only paints and reports.
pub struct AppSwitcher<'a> {
    pub entries: &'a [OpenApp<'a>],
    pub status: Option<&'a str>,
    /// Each row carries a close button (inside a Dome, where a page closes
    /// from the menu that lists it).
    pub closable: bool,
}

/// A host panel behind the mark: see [`Titlebar::mark_panel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkPanel<'a> {
    /// The panel is showing.
    pub open: bool,
    /// The mark's accessible name and hover help, in the host's language.
    pub label: &'a str,
}

/// Everything the bar names and carries. `Default` is an unnamed window with the Rasat mark
/// and nothing else, so a call site spells out only what it adds.
pub struct Titlebar<'a> {
    /// The app's name, in the card-title token and the foreground ink.
    pub title: &'a str,
    /// Whether to paint the app name beside its mark. The platform window title
    /// remains unchanged when this is false.
    pub show_title: bool,
    /// Unsaved work: paints the accent dot after the app name or mark.
    pub dirty: bool,
    /// What sits in the mark square.
    pub mark: Mark<'a>,
    /// Optional brand action (e.g. Home); the app switcher takes precedence.
    pub mark_action: Option<&'a str>,
    /// File, View, Help — the chips between the wordmark and the drag band. The
    /// RUNNER fills this for every app (see `app::run`); an app contributes
    /// items, never the bar itself.
    pub app_switcher: Option<AppSwitcher<'a>>,
    /// The host draws a panel of its own behind the mark, in place of the
    /// switcher's list. The mark then toggles it
    /// ([`TitlebarResponse::mark_panel_toggled`]), is drawn attached to it while
    /// open, and reports where it hangs from ([`TitlebarResponse::mark_anchor`]).
    pub mark_panel: Option<MarkPanel<'a>>,
    pub menus: &'a [crate::components::menu::Menu<'a>],
    /// The app's pages as segmented tabs, after the menus. The runner fills this
    /// from `KitApp::tabs`.
    pub tabs: &'a [crate::components::menu::Tab<'a>],
    /// A unified window strip: catalogue mark, work tabs and native controls.
    pub work_tabs: Option<&'a [crate::components::tabs::HorizontalTab<'a>]>,
    /// An add button after the last work tab, named by this text ("New tab").
    pub work_tab_add: Option<&'a str>,
    /// The right-click menu on each work tab; None gives the tabs no menu.
    pub work_tab_menu: Option<crate::components::tabs::TabMenu>,
    /// The app's find field, after menus/tabs and before the drag space.
    pub search: Option<Search<'a>>,
    pub search_federator: Option<&'a crate::components::search::Federator>,
    pub search_context: crate::components::search::Context,
    pub search_scope: Option<crate::components::shell::Scope<'a>>,
    /// Content between the title and the trailing slot — tabs beside the name. It sits
    /// inside the drag region and takes the pointer where it places a control.
    pub leading: Option<SlotContent<'a>>,
    /// Content of declared width left of the window controls, outside the drag region.
    pub trailing: Option<Slot<'a>>,
    /// Minimize, maximize/restore and close, drawn flush right. The family default is
    /// `true`; a host that owns the window itself sets it `false` — a page running
    /// inside Rasat Dome, which draws its own single window around every app and
    /// reduces switching to redrawing a different buffer, has nothing for these to
    /// control. `File > Quit` (and any other route to [`egui::ViewportCommand::Close`])
    /// is unaffected: this only withholds the three buttons.
    pub window_controls: bool,
    /// Optional app-owned panel visibility; enables the four layout controls.
    pub layout: Option<LayoutState>,
}

impl Default for Titlebar<'_> {
    fn default() -> Self {
        Self {
            title: "",
            show_title: true,
            dirty: false,
            mark: Mark::default(),
            mark_action: None,
            app_switcher: None,
            mark_panel: None,
            menus: &[],
            tabs: &[],
            work_tabs: None,
            work_tab_add: None,
            work_tab_menu: None,
            search: None,
            search_federator: None,
            search_context: crate::components::search::Context::default(),
            search_scope: None,
            leading: None,
            trailing: None,
            window_controls: true,
            layout: None,
        }
    }
}

/// Which control was hit this frame, and where the bar put things. The bar has already
/// sent the matching viewport command; the flags let an app react to the same click.
#[derive(Clone, Debug, PartialEq)]
pub struct TitlebarResponse {
    /// The whole bar.
    pub rect: Rect,
    /// Where a press starts a window drag and a double-click toggles maximized: from the
    /// left edge to the trailing slot (or, without one, to the window controls).
    pub drag_rect: Rect,
    /// Minimize was clicked (`ViewportCommand::Minimized(true)` sent).
    pub minimize: bool,
    /// Maximize/Restore was clicked, or the drag region double-clicked
    /// (`ViewportCommand::Maximized(!maximized)` sent).
    pub maximize_toggled: bool,
    /// Close was clicked (`ViewportCommand::Close` sent).
    pub close: bool,
    /// The id of the menu row chosen this frame, if any.
    pub menu: Option<String>,
    /// The named brand action was clicked.
    pub mark_clicked: bool,
    pub switcher_open: bool,
    /// The mark was clicked while it fronts a host panel ([`Titlebar::mark_panel`]).
    pub mark_panel_toggled: bool,
    /// Where a host panel hangs from: the mark's square, down to the bar's
    /// bottom edge. `Rect::NOTHING` without one.
    pub mark_anchor: Rect,
    pub activate_window: Option<u64>,
    /// The switcher row whose close button was clicked this frame.
    pub close_window: Option<u64>,
    /// The id of the page tab clicked this frame, if any.
    pub tab: Option<String>,
    pub work_tab: Option<crate::components::tabs::HorizontalTabAction>,
    /// A row chosen from a work tab's right-click menu, with the tab's index.
    pub work_tab_command: Option<(usize, crate::components::tabs::TabCommand)>,
    /// Present when the query changed or Enter submitted it.
    pub search: Option<SearchResponse>,
    pub scope_event: Option<crate::components::shell::ShellEvent>,
    /// A window drag began this frame (`ViewportCommand::StartDrag` sent).
    pub drag_started: bool,
    /// Updated panel visibility after a layout button or menu action.
    pub layout: Option<LayoutState>,
}

impl Default for TitlebarResponse {
    /// Nothing hit and no geometry yet — `Rect::NOTHING` for both rects, since `egui::Rect`
    /// has no default of its own.
    fn default() -> Self {
        Self {
            rect: Rect::NOTHING,
            drag_rect: Rect::NOTHING,
            minimize: false,
            maximize_toggled: false,
            close: false,
            menu: None,
            mark_clicked: false,
            switcher_open: false,
            mark_panel_toggled: false,
            mark_anchor: Rect::NOTHING,
            activate_window: None,
            close_window: None,
            tab: None,
            work_tab: None,
            work_tab_command: None,
            search: None,
            scope_event: None,
            drag_started: false,
            layout: None,
        }
    }
}

/// Show the bar as the top panel of `ctx`. Call once per frame, before the app's other
/// panels, exactly where the four hand-written copies were called.
pub fn show(ctx: &egui::Context, spec: Titlebar<'_>) -> TitlebarResponse {
    let palette = crate::design::palette::current();
    let mut out = TitlebarResponse::default();
    let Titlebar {
        title,
        show_title,
        dirty,
        mark,
        mark_action,
        menus,
        app_switcher,
        mark_panel,
        tabs,
        work_tabs,
        work_tab_add,
        work_tab_menu,
        search,
        search_federator,
        search_context,
        search_scope,
        leading,
        trailing,
        window_controls,
        layout,
    } = spec;
    let unified = work_tabs.is_some();
    let trailing_w = trailing.as_ref().map_or(0.0, |slot| slot.width);
    egui::TopBottomPanel::top("kit-titlebar")
        .exact_height(if unified {
            crate::components::tabs::HORIZONTAL_TAB_RAIL_HEIGHT
        } else {
            HEIGHT
        })
        .frame(
            egui::Frame::NONE
                .fill(palette.panel)
                .stroke(Stroke::new(1.0, palette.edge)),
        )
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            out.rect = rect;
            let window_left = rect.right()
                - if window_controls {
                    WINDOW_CONTROLS_W
                } else {
                    0.0
                };
            // Keep identity and native controls usable in very narrow windows.
            let layout = layout.filter(|_| window_left - rect.left() >= layout::WIDTH + 60.0);
            let controls_left = window_left - layout.map_or(0.0, |_| layout::WIDTH);
            let drag_rect = Rect::from_min_max(
                rect.min,
                Pos2::new((controls_left - trailing_w).max(rect.left()), rect.bottom()),
            );
            out.drag_rect = drag_rect;
            // The drag region is registered FIRST so anything a slot places inside it is
            // registered later and wins the pointer.
            let drag = ui.interact(
                drag_rect,
                ui.id().with("window-drag"),
                Sense::click_and_drag() - Sense::FOCUSABLE,
            );
            // Native move grabs can consume the release, so recognize the second
            // press ourselves before handing another gesture to the compositor.
            // A menu can own the click while this background owns the drag:
            // require both targets, and cancel the pair on any other press.
            if ctx.input(|input| input.pointer.button_pressed(egui::PointerButton::Primary)) {
                let owns_press = drag.is_pointer_button_down_on()
                    && ctx.viewport(|viewport| {
                        viewport
                            .hits
                            .click
                            .as_ref()
                            .is_some_and(|hit| hit.id == drag.id)
                    });
                let key = drag.id.with(("previous-native-press", ctx.viewport_id()));
                let previous = ctx.data_mut(|data| data.remove_temp::<(f64, Pos2)>(key));
                if owns_press {
                    let (time, pos) = ctx.input(|input| (input.time, input.pointer.interact_pos()));
                    if let Some(pos) = pos {
                        let options = ctx.options(|options| options.input_options);
                        let second_press = previous.is_some_and(|(last_time, last_pos)| {
                            (0.0..options.max_double_click_delay).contains(&(time - last_time))
                                && pos.distance(last_pos) <= options.max_click_dist
                        });
                        if second_press {
                            toggle_maximized(ctx);
                            out.maximize_toggled = true;
                        } else {
                            ctx.data_mut(|data| data.insert_temp(key, (time, pos)));
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                            out.drag_started = true;
                        }
                    }
                }
            }

            let mark_rect = Rect::from_center_size(
                Pos2::new(rect.left() + MARK_CENTER_X, rect.center().y),
                Vec2::splat(if unified { 24.0 } else { MARK_SIZE }),
            );
            if app_switcher.is_none() {
                if let Some(label) = mark_action {
                    let response = ui.interact(
                        mark_rect.expand(8.0),
                        ui.id().with("brand-action"),
                        Sense::click(),
                    );
                    crate::components::a11y_label(&response, label);
                    crate::components::focus_ring(ui.painter(), &response, Radius::Inset);
                    out.mark_clicked = crate::components::tooltip(response, label).clicked();
                }
            }
            if let Some(MarkPanel { open, label: name }) = mark_panel {
                let hit_rect = mark_rect.expand(8.0);
                let response = ui.interact(hit_rect, ui.id().with("mark-panel"), Sense::click());
                crate::components::a11y_label(&response, name);
                let response = crate::components::tooltip(response, name);
                let hover = ctx.animate_bool(response.id.with("hover"), response.hovered() || open);
                let anchor =
                    Rect::from_min_max(hit_rect.min, Pos2::new(hit_rect.right(), rect.bottom()));
                if open {
                    ui.painter().rect_filled(
                        anchor,
                        egui::CornerRadius {
                            nw: Radius::Inset.pt() as u8,
                            ne: Radius::Inset.pt() as u8,
                            sw: 0,
                            se: 0,
                        },
                        palette.well,
                    );
                } else if hover > 0.0 {
                    ui.painter().rect_filled(
                        hit_rect,
                        Radius::Inset,
                        palette.accent_soft.gamma_multiply(hover),
                    );
                }
                crate::components::focus_ring_at(
                    ui.painter(),
                    hit_rect,
                    response.has_focus(),
                    Radius::Inset,
                );
                out.mark_anchor = anchor;
                out.mark_panel_toggled = response.clicked();
            }
            if let Some(switcher) = app_switcher.filter(|_| mark_panel.is_none()) {
                let hit_rect = mark_rect.expand(8.0);
                let response = ui.interact(hit_rect, ui.id().with("app-switcher"), Sense::click());
                crate::components::a11y_label(&response, "Switch app");
                let response = crate::components::tooltip(response, "Switch app");
                let open =
                    egui::Popup::is_id_open(ctx, egui::Popup::default_response_id(&response));
                let hover = ctx.animate_bool(response.id.with("hover"), response.hovered() || open);
                if open {
                    let attached = Rect::from_min_max(
                        hit_rect.min,
                        Pos2::new(hit_rect.right(), rect.bottom()),
                    );
                    ui.painter().rect_filled(
                        attached,
                        egui::CornerRadius {
                            nw: Radius::Inset.pt() as u8,
                            ne: Radius::Inset.pt() as u8,
                            sw: 0,
                            se: 0,
                        },
                        palette.well,
                    );
                } else if hover > 0.0 {
                    ui.painter().rect_filled(
                        hit_rect,
                        Radius::Inset,
                        palette.accent_soft.gamma_multiply(hover),
                    );
                }
                crate::components::focus_ring_at(
                    ui.painter(),
                    hit_rect,
                    response.has_focus(),
                    Radius::Inset,
                );
                // Flush with the mark: no margin and no edge, so the open menu and
                // the mark it hangs from read as one surface (owner, 2026-09-22).
                let popup_frame = crate::components::menu::popup_frame()
                    .inner_margin(0.0)
                    .stroke(Stroke::NONE)
                    .fill(palette.well)
                    .corner_radius(egui::CornerRadius {
                        nw: 0,
                        ne: 8,
                        sw: 8,
                        se: 8,
                    });
                out.switcher_open = egui::Popup::menu(&response)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .align(egui::RectAlign::BOTTOM_START)
                    .align_alternatives(&[])
                    .style(crate::components::menu::popup_style)
                    .frame(popup_frame)
                    .anchor(Rect::from_min_max(
                        hit_rect.min,
                        Pos2::new(hit_rect.right(), rect.bottom()),
                    ))
                    .gap(0.0)
                    .width(240.0)
                    .show(|ui| {
                        ui.set_width(240.0);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        if let Some(status) = switcher.status {
                            ui.add(egui::Label::new(Token::Body.rich(status, palette)).wrap());
                        }
                        let mut rows = |ui: &mut egui::Ui| {
                            for app in switcher.entries {
                                let (rect, response) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 36.0),
                                    Sense::click(),
                                );
                                response.widget_info(|| {
                                    egui::WidgetInfo::selected(
                                        egui::WidgetType::SelectableLabel,
                                        true,
                                        app.current,
                                        app.label,
                                    )
                                });
                                if response.hovered() || response.has_focus() {
                                    ui.painter().rect_filled(rect, 0.0, palette.accent_soft);
                                }
                                crate::components::focus_ring_at(
                                    ui.painter(),
                                    rect,
                                    response.has_focus(),
                                    3.0,
                                );
                                let ink = if app.current {
                                    palette.accent
                                } else {
                                    palette.fg
                                };
                                let painter =
                                    ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
                                let icon_rect = Rect::from_center_size(
                                    Pos2::new(rect.left() + 20.0, rect.center().y),
                                    Vec2::splat(22.0),
                                );
                                match app.icon {
                                    AppIcon::Texture(texture) => {
                                        painter.image(
                                            texture,
                                            icon_rect,
                                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                            Color32::WHITE,
                                        );
                                    }
                                    AppIcon::Vector(icon) => draw_icon(
                                        &painter,
                                        icon_rect,
                                        icon,
                                        crate::design::palette::application_icon_ink(app.label),
                                    ),
                                }
                                let dot_x = if switcher.closable {
                                    rect.right() - 40.0
                                } else {
                                    rect.right() - 10.0
                                };
                                if app.current {
                                    painter.circle_filled(
                                        Pos2::new(dot_x, rect.center().y),
                                        3.0,
                                        ink,
                                    );
                                }
                                let galley = egui::WidgetText::from(
                                    Token::Body.rich(app.label, palette).color(ink),
                                )
                                .into_galley(
                                    ui,
                                    Some(egui::TextWrapMode::Truncate),
                                    rect.width() - 64.0,
                                    egui::FontSelection::Default,
                                );
                                painter.galley(
                                    Pos2::new(
                                        rect.left() + 40.0,
                                        rect.center().y - galley.size().y / 2.0,
                                    ),
                                    galley,
                                    ink,
                                );
                                if response.hovered() {
                                    crate::components::tooltip(response.clone(), app.window_title);
                                }
                                let closed = switcher.closable && {
                                    let x_rect = Rect::from_min_max(
                                        Pos2::new(rect.right() - 30.0, rect.top()),
                                        rect.max,
                                    );
                                    let x = ui.interact(
                                        x_rect,
                                        ui.id().with(("close-window", app.id)),
                                        Sense::click(),
                                    );
                                    let name = format!(
                                        "{} {}",
                                        crate::text::strings::word(
                                            crate::text::strings::Word::Close
                                        ),
                                        app.label
                                    );
                                    crate::components::a11y_label(&x, &name);
                                    if x.hovered() {
                                        painter.rect_filled(x_rect, 3.0, palette.danger_wash);
                                    }
                                    Token::Body.paint(
                                        &painter,
                                        x_rect.center(),
                                        Align2::CENTER_CENTER,
                                        "×",
                                        if x.hovered() {
                                            palette.danger
                                        } else {
                                            palette.fg_dim
                                        },
                                    );
                                    x.clicked()
                                };
                                if closed {
                                    out.close_window = Some(app.id);
                                } else if response.clicked() {
                                    out.activate_window = Some(app.id);
                                    ui.close();
                                }
                            }
                        };
                        // Async results can outgrow the Area's remembered loading/short
                        // roster size. Give the list its actual screen budget before a
                        // ScrollArea reads available_height; max_height alone cannot
                        // enlarge that remembered rectangle.
                        let row_count = switcher.entries.len() as f32;
                        let rows_height = row_count * 36.0;
                        let preceding = ui.cursor().top() - ui.max_rect().top();
                        // Budget from the stable titlebar anchor, not the popup's
                        // temporarily constrained position from its previous size.
                        let remaining = (ctx.content_rect().bottom()
                            - rect.bottom()
                            - popup_frame.total_margin().sum().y
                            - preceding)
                            .max(0.0);
                        ui.set_height(preceding + rows_height.min(remaining));
                        if rows_height <= remaining {
                            rows(ui);
                        } else {
                            crate::components::scroll::ScrollArea::vertical()
                                .max_height(remaining)
                                .auto_shrink([false, false])
                                .show(ui, rows);
                        }
                    })
                    .is_some();
            }
            match mark {
                Mark::Rasat => {
                    draw_rasat_mark(ui.painter(), mark_rect, palette.accent, palette.panel);
                }
                Mark::Icon(icon) => draw_icon(ui.painter(), mark_rect, icon, palette.accent),
                Mark::Custom(paint) => paint(ui.painter(), mark_rect, palette),
            }
            let mut last = mark_rect;
            if show_title && !unified {
                last = Token::Control.paint(
                    ui.painter(),
                    Pos2::new(mark_rect.right() + TITLE_GAP, rect.center().y),
                    Align2::LEFT_CENTER,
                    title,
                    palette.fg,
                );
            }
            if dirty {
                last = Token::Metadata.paint(
                    ui.painter(),
                    Pos2::new(last.right() + DIRTY_GAP, rect.center().y),
                    Align2::LEFT_CENTER,
                    DIRTY_DOT,
                    palette.accent,
                );
            }

            let mut band_left = last.right() + BAND_GAP;
            if !unified && !menus.is_empty() {
                let band = Rect::from_min_max(
                    Pos2::new(last.right() + MENU_GAP, rect.top()),
                    Pos2::new(drag_rect.right(), rect.bottom()),
                );
                out.menu = crate::components::menu::bar(ui, band, menus);
                // Chips lay out left to right from the wordmark; whatever the app
                // puts in `leading` starts after the room they took — which at phone
                // width is the room the COMPACT chip took, or none at all, so the
                // question is asked of `width_in` (what was drawn) and not of `width`
                // (what three chips would have liked).
                band_left = band.left()
                    + crate::components::menu::width_in(ui, band.width(), menus)
                    + BAND_GAP;
            }
            if let Some(work_tabs) = work_tabs {
                // Leave a guaranteed window-drag target even when tabs overflow.
                let right = (drag_rect.right() - 72.0).max(band_left);
                let band = Rect::from_min_max(
                    Pos2::new(band_left, rect.top()),
                    Pos2::new(right, rect.bottom()),
                );
                if band.width() > 0.0 {
                    let mut row = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(band)
                            .layout(egui::Layout::left_to_right(egui::Align::Min)),
                    );
                    row.set_clip_rect(band.intersect(ui.clip_rect()));
                    if let Some(menu) = work_tab_menu {
                        let rail = crate::components::tabs::window_tabs_with_menu(
                            &mut row,
                            "window-work-tabs",
                            work_tabs,
                            work_tab_add,
                            menu,
                        );
                        out.work_tab = rail.action;
                        out.work_tab_command = rail.command;
                    } else {
                        out.work_tab = crate::components::tabs::window_tabs_with_add(
                            &mut row,
                            "window-work-tabs",
                            work_tabs,
                            work_tab_add,
                        );
                    }
                }
            }
            if !tabs.is_empty() {
                let band = Rect::from_min_max(
                    Pos2::new(band_left + TAB_GAP, rect.top() + TAB_INSET),
                    Pos2::new(drag_rect.right(), rect.bottom() - TAB_INSET),
                );
                out.tab = crate::components::menu::tabs(ui, band, tabs);
                band_left = band.left()
                    + tabs
                        .iter()
                        .map(|tab| {
                            Token::Control
                                .layout_no_wrap(ui.painter(), tab.label, palette.fg)
                                .size()
                                .x
                                + TAB_PAD
                        })
                        .sum::<f32>()
                    + BAND_GAP;
            }
            if let Some(mut search) = search {
                let available = (drag_rect.right() - band_left).max(0.0);
                let width = available.min(SEARCH_MAX_W);
                if width >= SEARCH_MIN_W {
                    let band = Rect::from_min_max(
                        Pos2::new(band_left, rect.top() + SEARCH_INSET_Y),
                        Pos2::new(band_left + width, rect.bottom() - SEARCH_INSET_Y),
                    );
                    let mut search_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(band)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    let before = search.value.clone();
                    let state_id = search_ui.id().with("titlebar-semantic-well");
                    let mut state = ctx.data(|data| {
                        data.get_temp::<crate::components::shell::ShellState>(state_id)
                            .unwrap_or_default()
                    });
                    state.query.clone_from(&search.value);
                    let focus_request_id = state_id.with("focus-requested");
                    let was_requested =
                        ctx.data(|data| data.get_temp(focus_request_id).unwrap_or(false));
                    if search.focus && !was_requested {
                        state.request_focus();
                    }
                    let well = crate::components::shell::well_scoped(
                        &mut search_ui,
                        band,
                        &mut state,
                        search_federator,
                        &search_context,
                        search_scope,
                    );
                    if matches!(
                        well.event,
                        crate::components::shell::ShellEvent::Facet(..)
                            | crate::components::shell::ShellEvent::Place(..)
                    ) {
                        out.scope_event = Some(well.event.clone());
                    }
                    let hit = match well.event {
                        crate::components::shell::ShellEvent::Hit(hit) => Some(hit),
                        _ => None,
                    };
                    let mut field = well.response;
                    crate::components::a11y_text_field(
                        &mut search_ui,
                        &mut field,
                        search.a11y,
                        &mut state.query,
                    );
                    let submitted = field.lost_focus()
                        && search_ui.input(|input| input.key_pressed(egui::Key::Enter));
                    search.value.clone_from(&state.query);
                    ctx.data_mut(|data| data.insert_temp(state_id, state));
                    // A submitted search is the one event that intentionally keeps the
                    // field active: apps commonly run find-next in their subsequent update,
                    // which moves focus into their document, then request the field again for
                    // the next Enter. Re-arm the request for that next frame. Ordinary focus
                    // navigation never submits, so Tab, Shift+Tab, and Escape stay consumed.
                    search_ui.ctx().data_mut(|data| {
                        data.insert_temp(focus_request_id, search.focus && !submitted);
                    });
                    if search.value != before || submitted || hit.is_some() {
                        out.search = Some(SearchResponse {
                            hit,
                            value: search.value,
                            submitted,
                        });
                    }
                    band_left = band.right() + BAND_GAP;
                }
            }
            if let Some(leading) = leading {
                let band = Rect::from_min_max(
                    Pos2::new(band_left, rect.top()),
                    Pos2::new(drag_rect.right(), rect.bottom()),
                );
                if band.width() > 0.0 {
                    leading(ui, band);
                }
            }
            if let Some(slot) = trailing {
                let slot_rect = Rect::from_min_max(
                    Pos2::new(controls_left - slot.width, rect.top()),
                    Pos2::new(controls_left, rect.bottom()),
                );
                (slot.content)(ui, slot_rect);
            }

            if let Some(state) = layout {
                out.layout = layout::show(
                    ui,
                    Rect::from_min_max(
                        Pos2::new(controls_left, rect.top()),
                        Pos2::new(window_left, rect.bottom()),
                    ),
                    state,
                    palette,
                );
            }
            if window_controls {
                #[cfg(not(target_arch = "wasm32"))]
                let mut left = window_left;
                #[cfg(target_arch = "wasm32")]
                let left = window_left;
                #[cfg(not(target_arch = "wasm32"))]
                {
                    if window_control(
                        ui,
                        left,
                        rect,
                        crate::text::strings::word(crate::text::strings::Word::Minimize),
                        "—",
                        false,
                    )
                    .clicked()
                    {
                        // Inside a Dome the buttons are Dome's: the page stays whole.
                        if !dome_window("minimize") {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                        out.minimize = true;
                    }
                    left += WINDOW_CONTROL_W;
                    let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
                    let label = crate::text::strings::word(if maximized {
                        crate::text::strings::Word::Restore
                    } else {
                        crate::text::strings::Word::Maximize
                    });
                    let glyph = if maximized { "❐" } else { "□" };
                    if window_control(ui, left, rect, label, glyph, false).clicked() {
                        if !dome_window("maximize") {
                            toggle_maximized(ctx);
                        }
                        out.maximize_toggled = true;
                    }
                    left += WINDOW_CONTROL_W;
                }
                if window_control(
                    ui,
                    left,
                    rect,
                    crate::text::strings::word(crate::text::strings::Word::Close),
                    "×",
                    true,
                )
                .clicked()
                {
                    // A browser has no window to close: leave for the page above, the
                    // family's home. eframe turns the same-tab URL into a navigation.
                    #[cfg(target_arch = "wasm32")]
                    ctx.open_url(egui::OpenUrl::same_tab("../"));
                    #[cfg(not(target_arch = "wasm32"))]
                    if !dome_window("close") {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    out.close = true;
                }
            }
        });
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    resize_frame(ctx);
    out
}

/// Inside a Dome a window button acts on Dome's own window and closing quits
/// Dome, never just this page (owner, 2026-09-22). `false` outside a Dome, or
/// when Dome did not answer, so the caller acts on its own window instead.
#[cfg(not(target_arch = "wasm32"))]
fn dome_window(op: &str) -> bool {
    #[cfg(feature = "app")]
    return crate::app::dome::inside() && crate::app::dome::window(op).is_ok();
    #[cfg(not(feature = "app"))]
    return {
        let _ = op;
        false
    };
}

/// Native decorations are disabled, so their resize targets belong to this frame.
/// Small foreground areas keep the target above content without covering the body.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn resize_frame(ctx: &egui::Context) {
    if ctx.viewport(|viewport| viewport.builder.resizable == Some(false))
        || ctx.input(|input| {
            input.viewport().maximized == Some(true) || input.viewport().fullscreen == Some(true)
        })
    {
        return;
    }
    use egui::viewport::ResizeDirection as D;
    let rect = ctx.viewport_rect();
    let edge = 6.0;
    let corner = 12.0;
    let (left, right, top, bottom) = (rect.left(), rect.right(), rect.top(), rect.bottom());
    let regions = [
        (
            D::NorthWest,
            Rect::from_min_max(Pos2::new(left, top), Pos2::new(left + corner, top + corner)),
        ),
        (
            D::North,
            Rect::from_min_max(
                Pos2::new(left + corner, top),
                Pos2::new(right - corner, top + edge),
            ),
        ),
        (
            D::NorthEast,
            Rect::from_min_max(
                Pos2::new(right - corner, top),
                Pos2::new(right, top + corner),
            ),
        ),
        (
            D::East,
            Rect::from_min_max(
                Pos2::new(right - edge, top + corner),
                Pos2::new(right, bottom - corner),
            ),
        ),
        (
            D::SouthEast,
            Rect::from_min_max(
                Pos2::new(right - corner, bottom - corner),
                Pos2::new(right, bottom),
            ),
        ),
        (
            D::South,
            Rect::from_min_max(
                Pos2::new(left + corner, bottom - edge),
                Pos2::new(right - corner, bottom),
            ),
        ),
        (
            D::SouthWest,
            Rect::from_min_max(
                Pos2::new(left, bottom - corner),
                Pos2::new(left + corner, bottom),
            ),
        ),
        (
            D::West,
            Rect::from_min_max(
                Pos2::new(left, top + corner),
                Pos2::new(left + edge, bottom - corner),
            ),
        ),
    ];
    for (index, (direction, region)) in regions.into_iter().enumerate() {
        let cursor = match direction {
            D::North | D::South => egui::CursorIcon::ResizeVertical,
            D::East | D::West => egui::CursorIcon::ResizeHorizontal,
            D::NorthWest | D::SouthEast => egui::CursorIcon::ResizeNwSe,
            D::NorthEast | D::SouthWest => egui::CursorIcon::ResizeNeSw,
        };
        egui::Area::new(egui::Id::new(("kit-window-resize", index)))
            .order(egui::Order::Foreground)
            .fixed_pos(region.min)
            .movable(false)
            .sense(Sense::hover())
            .constrain(false)
            .show(ctx, |ui| {
                let (_, response) =
                    ui.allocate_exact_size(region.size(), Sense::drag() - Sense::FOCUSABLE);
                let response = response.on_hover_cursor(cursor);
                if response.is_pointer_button_down_on()
                    && ctx.input(|input| input.pointer.button_pressed(egui::PointerButton::Primary))
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
                }
            });
    }
}

fn toggle_maximized(ctx: &egui::Context) {
    let maximized = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
}

/// One window control: a `WINDOW_CONTROL_W`-wide, bar-tall click target with a centred
/// glyph. Hover washes it in the accent, or in the danger wash for the destructive one,
/// whose glyph also turns to the danger ink.
fn window_control(
    ui: &mut egui::Ui,
    left: f32,
    title_rect: Rect,
    accessible: &str,
    glyph: &str,
    destructive: bool,
) -> egui::Response {
    let palette = crate::design::palette::current();
    let rect = Rect::from_min_max(
        Pos2::new(left, title_rect.top()),
        Pos2::new(left + WINDOW_CONTROL_W, title_rect.bottom()),
    );
    let response = ui.interact(rect, ui.id().with(accessible), Sense::click());
    crate::components::a11y_label(&response, accessible);
    let t = crate::components::hover_t(ui, &response);
    if t > 0.0 {
        ui.painter().rect_filled(
            rect,
            0.0,
            if destructive {
                palette.danger_wash
            } else {
                palette.accent_soft
            }
            .gamma_multiply(t),
        );
    }
    crate::components::focus_ring(ui.painter(), &response, 0.0);
    Token::Control.paint(
        ui.painter(),
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        if destructive && response.hovered() {
            palette.danger
        } else {
            palette.fg_dim
        },
    );
    response
}

/// Rasat's observation mark: an eye, with a crescent as its iris and a focused point in the
/// opening. The crescent is Turkish-inspired without turning the application into a flag
/// badge. Drawn in `ink` on a `cutout` of the surface it sits on; fills the square in `rect`.
pub fn draw_rasat_mark(painter: &Painter, rect: Rect, ink: Color32, cutout: Color32) {
    let side = rect.width().min(rect.height());
    let scale = side / 24.0;
    let origin = rect.center() - Vec2::splat(12.0 * scale);
    let point = |x: f32, y: f32| Pos2::new(origin.x + x * scale, origin.y + y * scale);
    let mut eye = Vec::with_capacity(34);
    for step in 0..=16 {
        let t = step as f32 / 16.0;
        eye.push(cubic(
            point(3.7, 12.0),
            point(7.4, 5.5),
            point(16.6, 5.5),
            point(20.3, 12.0),
            t,
        ));
    }
    for step in 1..=16 {
        let t = step as f32 / 16.0;
        eye.push(cubic(
            point(20.3, 12.0),
            point(16.6, 18.5),
            point(7.4, 18.5),
            point(3.7, 12.0),
            t,
        ));
    }
    painter.add(egui::Shape::line(eye, Stroke::new(1.65 * scale, ink)));
    painter.circle_filled(point(11.4, 12.0), 3.75 * scale, ink);
    painter.circle_filled(point(13.25, 10.85), 3.45 * scale, cutout);
    painter.circle_filled(point(14.45, 12.9), 0.95 * scale, ink);
}

fn cubic(a: Pos2, b: Pos2, c: Pos2, d: Pos2, t: f32) -> Pos2 {
    let u = 1.0 - t;
    let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    Pos2::new(
        a.x * weights[0] + b.x * weights[1] + c.x * weights[2] + d.x * weights[3],
        a.y * weights[0] + b.y * weights[1] + c.y * weights[2] + d.y * weights[3],
    )
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
