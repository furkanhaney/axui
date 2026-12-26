//! Common components and design tokens for `use axui::prelude::*`.

// --- values a component needs before it can be called ---
pub use crate::app::close_guard::{CloseChoice, CloseGuard, ClosePrompt};
pub use crate::components::labels::{
    A11y, ClearLabel, Count, Desc, Id, Placeholder, Primary, Secondary, Tooltip, Value,
};
pub use crate::components::tabs::{HorizontalTab, HorizontalTabAction};
pub use crate::components::titlebar::{self, Mark};
pub use crate::components::CompactStateButtonKind;
pub use crate::components::Overflow;
pub use crate::design::geometry::{Pad, PillGeometry, Radius, RowMetrics};
pub use crate::design::icons::Icon;
pub use crate::design::palette::{self, Palette};
pub use crate::design::typography::Token;

pub use crate::components::chart::categorical;
pub use crate::components::color::{to_color32, to_hex};
pub use crate::components::{blocked_help, dashboard_card_grid, dashboard_stat_grid};

#[cfg(feature = "egui")]
pub use drawn::*;

/// The components for apps written to egui itself.
#[cfg(feature = "egui")]
mod drawn {
    pub use crate::components::titlebar::{Slot, Titlebar, TitlebarResponse};

    // --- cards ---
    pub use crate::components::panel::{editor_card, nav_panel, raised_panel, selectable_card};
    pub use crate::components::{card, choice_card, one_level_card, thumb_tile};

    // --- wells ---
    pub use crate::components::panel::{
        caution_well, command_field_well, compact_editor_well, danger_well, editor_well,
    };

    // --- headers ---
    pub use crate::components::metric::resource_header;
    pub use crate::components::panel::left_edge_separator;
    pub use crate::components::settings::fold_row;
    pub use crate::components::{
        band_group_rule, fold_header, fold_section, page_header, section_header,
    };

    // --- buttons ---
    pub use crate::components::settings::toggle_chip;
    pub use crate::components::{
        button_primary, button_secondary, choice_pill, compact_state_button, icon_button_at,
    };

    // --- inputs ---
    pub use crate::components::dial::dial;
    pub use crate::components::inputs::{choice_field, number_field};
    pub use crate::components::settings::seg_pick;
    pub use crate::components::{
        code_field, monospace_field, password_field, prose_field, search_field, segmented_tab, slider,
        stepped_slider, switch_row, text_field, title_field_at,
    };

    // --- colour ---
    pub use crate::components::color::{
        color_field, hex_field, none_swatch, swatch,
    };

    // --- navigation ---
    pub use crate::components::nav_item;
    pub use crate::components::tabs::horizontal_tabs;

    // --- toolbars ---
    pub use crate::components::{
        toolbar_action, toolbar_icon_action, toolbar_icon_toggle, toolbar_menu_item,
        toolbar_split_action, toolbar_toggle,
    };

    // --- overlays ---
    pub use crate::components::panel::{
        danger_banner, feedback_strip, help_sheet, menu_bar, modal, preview_canvas, stage,
    };
    pub use crate::components::{dialog_footer, gate, gate_widget, overstage, tooltip};

    // --- pills & badges ---
    pub use crate::components::{
        badge_capsule, badge_w, band_chip, chip, count_pill, info_meter, meter_pill, score_pill,
        split_ink_label, stat_value,
    };

    // --- layout ---
    pub use crate::components::panel::equalize_close_peer_heights;
    pub use crate::components::{
        dashboard_create_card, label_value_row,
        label_value_row_at,
    };

    // --- charts ---
    pub use crate::components::chart::{lines, stacked_area};
}
