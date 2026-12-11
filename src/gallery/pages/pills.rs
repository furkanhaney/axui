use egui::{Pos2, Sense, Ui};

use crate::components as kit;
use crate::components::labels::A11y;
use crate::components::{BadgeTier, MeterInk, PillGlyph, PluginBadge};
use crate::design::icons::Icon;
use crate::design::palette;
use crate::design::typography::Token;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "pills",
    title: "Pills and meters",
    group: Group::Data,
    icon: Icon::Classify,
    summary: "Small read-only readouts for cards and rows: count and progress pills, \
              bars that carry their own reading, capability badges and medal chips. \
              Reach for a meter when a quantity has a total to be compared against, and a \
              count pill when it does not.",
    api: &[
        "components::count_pill",
        "components::count_pill_width",
        "components::meter_pill",
        "components::score_pill",
        "components::PillGlyph",
        "components::info_meter",
        "components::split_ink_label",
        "components::MeterInk",
        "components::badge_capsule",
        "components::badge_w",
        "components::PluginBadge",
        "components::BadgeTier",
        "components::panel::medal_detail_pill",
        "components::panel::campaign_medal_threshold_pill",
        "components::metric::resource_header",
        "components::metric::dial_row",
    ],
    accessibility: &[
        "Pills and meters are painted, not widgets: they carry no name of their own, so \
         the caller adds hover text or a label to the rect they return.",
        "A badge capsule returns its Response; apply the accessible name (the full \
         sentence in `detail`) and hover text yourself.",
        "An unknown meter value (None) is drawn empty and is different from zero, so an \
         unreadable sensor is not mistaken for an idle one.",
        "resource_header and dial rows expose their full label to assistive technology.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "pills",
            title: "Count, progress and score pills",
            about: "Anchored by their right-centre point; the well fills left to right.",
            run: pills,
        },
        Example {
            id: "meter",
            title: "Informative meter",
            about: "The reading sits inside the bar and switches ink at the fill edge.",
            run: meter,
        },
        Example {
            id: "badges",
            title: "Capability badges",
            about: "One capsule grammar; the tier sets the ink and ring weight.",
            run: badges,
        },
        Example {
            id: "medals",
            title: "Medal chips",
            about: "Caller-coloured chips; a reached threshold lights up without moving.",
            run: medals,
        },
        Example {
            id: "metrics",
            title: "Resource heading and dials",
            about: "An icon-led heading over a row of evenly divided dials.",
            run: metrics,
        },
    ],
    source: include_str!("pills.rs"),
};

// example: pills
fn pills(ui: &mut Ui, state: &mut State) {
    let done = state.count("pill done", 6);
    kit::slider(ui, A11y("Done"), done, 0..=12, "of 12");
    let done = *done;
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(460.0), 28.0),
        Sense::hover(),
    );
    let painter = ui.painter();
    let right = rect.right_center();
    let count = kit::count_pill(painter, right, &PillGlyph::Image, "128");
    let progress = Pos2::new(count.left() - 8.0, right.y);
    let meter = kit::meter_pill(painter, progress, &PillGlyph::Mode(Icon::Box), done, 12);
    let score = Pos2::new(meter.left() - 8.0, right.y);
    let text = format!("{}%", done * 100 / 12);
    kit::score_pill(
        painter,
        score,
        &PillGlyph::Shapes,
        done as f32 / 12.0,
        &text,
    );
    let width = kit::count_pill_width(painter, &PillGlyph::Image, "128");
    ui.label(format!("A count pill for \"128\" is {width:.0} pt wide"));
}
// end

// example: meter
fn meter(ui: &mut Ui, state: &mut State) {
    let used = state.count("meter used", 40);
    kit::slider(ui, A11y("Used"), used, 0..=100, "%");
    let used = *used as f32;
    let pal = palette::current();
    let ink = MeterInk {
        fill: pal.fg_faint,
        well: pal.panel,
        over_fill: pal.bg,
        over_well: pal.fg,
    };
    let (bar, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(460.0), 22.0),
        Sense::hover(),
    );
    let text = format!("{used:.0}% of 512 GB");
    kit::info_meter(
        ui.painter(),
        bar,
        Some(used / 100.0),
        &text,
        Token::Control,
        ink,
    );
    ui.add_space(6.0);
    let (unknown, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(460.0), 22.0),
        Sense::hover(),
    );
    kit::info_meter(
        ui.painter(),
        unknown,
        None,
        "No reading",
        Token::Control,
        ink,
    );
}
// end

// example: badges
fn badges(ui: &mut Ui, state: &mut State) {
    let tiers = [
        ("Read", BadgeTier::Read, "Reads your files"),
        ("Write", BadgeTier::Write, "Writes your files"),
        ("Network", BadgeTier::Network, "Talks to the network"),
        ("Warn", BadgeTier::Warn, "Runs unsandboxed code"),
    ];
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 20.0), Sense::hover());
    let mut x = rect.left();
    for (index, (label, tier, detail)) in tiers.into_iter().enumerate() {
        let badge = PluginBadge {
            icon: Some(Icon::Modules),
            label,
            detail,
            tier,
        };
        let id = ui.id().with(label);
        let sense = Sense::click();
        let active = *state.pick("badge picked") == index + 1;
        let response = kit::badge_capsule(
            ui,
            id,
            Pos2::new(x, rect.top() + 2.0),
            &badge,
            sense,
            active,
        );
        kit::a11y_label(&response, detail);
        if response.on_hover_text(detail).clicked() {
            *state.pick("badge picked") = index + 1;
        }
        x += kit::badge_w(ui, &badge) + 6.0;
    }
}
// end

// example: medals
fn medals(ui: &mut Ui, state: &mut State) {
    let gold = egui::Color32::from_rgb(0xd4, 0xaf, 0x37);
    let earned = state.count("medals earned", 1);
    kit::slider(ui, A11y("Medals earned"), earned, 0..=3, "of 3");
    let earned = *earned;
    ui.horizontal(|ui| {
        for (index, name) in ["Bronze", "Silver", "Gold"].into_iter().enumerate() {
            let (frame, ink) = kit::panel::campaign_medal_threshold_pill(gold, index < earned);
            frame.show(ui, |ui| ui.colored_label(ink, name));
        }
    });
    ui.add_space(6.0);
    kit::panel::medal_detail_pill(gold).show(ui, |ui| ui.colored_label(gold, "3 of 4 frames"));
}
// end

// example: metrics
fn metrics(ui: &mut Ui, _state: &mut State) {
    kit::metric::resource_header(ui, Icon::Cpu, "Processor");
    let cells = [
        kit::dial::Dial {
            label: Some("Load"),
            accessible_label: None,
            primary: "42%",
            capacity: Some("of 100%"),
            fraction: Some(0.42),
            reserve_capacity_band: false,
            size: crate::design::geometry::Scale::M,
        },
        kit::dial::Dial {
            label: Some("Memory"),
            accessible_label: None,
            primary: "9.1",
            capacity: Some("of 16 GB"),
            fraction: Some(0.57),
            reserve_capacity_band: false,
            size: crate::design::geometry::Scale::M,
        },
    ];
    let metrics = crate::design::geometry::RowMetrics {
        height: 110.0,
        vertical_inset: 4.0,
    };
    kit::metric::dial_row(ui, metrics, &cells);
}
// end
