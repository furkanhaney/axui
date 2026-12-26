//! The pages, one file each. A file holds its `PAGE` and the example
//! functions it fences; see the module docs in `gallery`.

use super::Page;

mod action_bar;
mod buttons;
mod cards;
mod charts;
mod chips;
mod color_fields;
mod colors;
mod dials;
mod explorer;
mod feedback;
mod file_icons;
mod headers;
mod helpers;
mod icons;
mod levels;
mod lists;
mod menus;
mod nav_rows;
mod page_layout;
mod pane;
mod panels;
mod pills;
mod select;
mod settings_controls;
mod sheet;
mod sidebar;
mod sliders;
mod stats;
mod surfaces;
mod switches;
mod table;
mod tabs;
mod text_fields;
mod toolbar;
mod typography;

/// Sidebar order. Grouping is by [`Page::group`]; within a group, this order.
pub(super) static ALL: &[Page] = &[
    colors::PAGE,
    typography::PAGE,
    icons::PAGE,
    file_icons::PAGE,
    helpers::PAGE,
    cards::PAGE,
    panels::PAGE,
    pane::PAGE,
    headers::PAGE,
    page_layout::PAGE,
    surfaces::PAGE,
    sidebar::PAGE,
    explorer::PAGE,
    action_bar::PAGE,
    nav_rows::PAGE,
    tabs::PAGE,
    menus::PAGE,
    buttons::PAGE,
    chips::PAGE,
    toolbar::PAGE,
    text_fields::PAGE,
    sliders::PAGE,
    switches::PAGE,
    color_fields::PAGE,
    settings_controls::PAGE,
    select::PAGE,
    sheet::PAGE,
    feedback::PAGE,
    stats::PAGE,
    levels::PAGE,
    table::PAGE,
    lists::PAGE,
    pills::PAGE,
    charts::PAGE,
    dials::PAGE,
];
