//! The contextual Hatch Creation tab, shown after the usual tabs while HATCH
//! runs, and opened at once, as in AutoCAD 2020. Its panels are AutoCAD's,
//! in another order: Boundaries, Properties, Origin, Options, Pattern (a
//! gallery of the patterns, as wide as the ribbon leaves room for) and Close
//! (its button is Finish). The gallery and the fields are drawn by the app
//! in slots (`hatch_tab_ui.rs`); the buttons run the commands below, which
//! answer HATCH's prompts (`hatch_tab.rs`).

use loricad_commands::Command;
use loricad_ui::icons;
use loricad_ui::ribbon::{Column, Item, Panel, Ribbon, Tab};

use crate::hatch_tab::{HatchTabEdit, Stage};
use crate::state::AppState;

/// The title of the contextual tab shown while HATCH runs.
pub const HATCH_CREATION_TAB: &str = "Hatch Creation";

/// The slot of the pattern gallery.
pub const PATTERN_GALLERY: &str = "hatch.patterns";
/// The slot of the scale (or spacing), angle and Double fields.
pub const PROPERTIES: &str = "hatch.properties";
/// The slot of the Associative switch and the island detection list.
pub const OPTIONS: &str = "hatch.options";

/// Room for the gallery: five swatches a row and the button that enlarges it.
pub const GALLERY_W: f32 = 196.0;
const PROPERTIES_W: f32 = 204.0;
const OPTIONS_W: f32 = 150.0;

pub(super) fn creation() -> Tab {
    let slot = |id, width| Column::Slot { id, width };
    Tab {
        title: HATCH_CREATION_TAB,
        panels: vec![
            Panel {
                title: "Boundaries",
                columns: vec![
                    Column::Large(Item::new(
                        "hatch.pick_points",
                        "Pick Points",
                        icons::HATCH_PICK_POINTS,
                    )),
                    Column::Large(Item::new(
                        "hatch.select",
                        "Select Objects",
                        icons::HATCH_SELECT,
                    )),
                ],
                ..Default::default()
            },
            Panel {
                title: "Properties",
                columns: vec![slot(PROPERTIES, PROPERTIES_W)],
                ..Default::default()
            },
            Panel {
                title: "Origin",
                columns: vec![Column::Large(Item::new(
                    "hatch.set_origin",
                    "Set Origin",
                    icons::HATCH_SET_ORIGIN,
                ))],
                ..Default::default()
            },
            Panel {
                title: "Options",
                columns: vec![slot(OPTIONS, OPTIONS_W)],
                ..Default::default()
            },
            Panel {
                title: "Pattern",
                columns: vec![Column::Stretch {
                    id: PATTERN_GALLERY,
                    width: GALLERY_W,
                }],
                ..Default::default()
            },
            Panel {
                title: "Close",
                columns: vec![Column::Large(Item::new(
                    "hatch.finish",
                    "Finish",
                    icons::HATCH_FINISH,
                ))],
                ..Default::default()
            },
        ],
        contextual: true,
        collapse_first: vec!["Origin", "Options"],
    }
}

/// `ribbon` with the Hatch Creation tab last.
pub fn with_hatch_tab(mut ribbon: Ribbon) -> Ribbon {
    ribbon.tabs.push(creation());
    ribbon
}

pub fn has_hatch_tab(ribbon: &Ribbon) -> bool {
    ribbon.tabs.iter().any(|t| t.title == HATCH_CREATION_TAB)
}

/// The tab to show once the ribbon changes from `from` (showing tab `active`)
/// to `to`, where `otherwise` is the tab `tab_after_change` chose. The
/// Hatch Creation tab opens on itself, noting in `before` the tab it
/// covered; when it goes, that tab comes back.
pub fn tab_after_hatch(
    active: usize,
    otherwise: usize,
    from: &Ribbon,
    to: &Ribbon,
    before: &mut Option<&'static str>,
) -> usize {
    match (has_hatch_tab(from), has_hatch_tab(to)) {
        (false, true) => {
            *before = from.tabs.get(active).map(|t| t.title);
            to.tabs.len().saturating_sub(1)
        }
        (true, false) => {
            let was_on_it = from.tabs.get(active).map(|t| t.title) == Some(HATCH_CREATION_TAB);
            let back = before.take().filter(|_| was_on_it);
            back.and_then(|title| to.tabs.iter().position(|t| t.title == title))
                .unwrap_or(otherwise)
        }
        _ => otherwise,
    }
}

/// The tab's buttons, for the command table. They run while HATCH does.
pub fn commands() -> Vec<Command<AppState>> {
    let button = |id, label, run: fn(&mut AppState)| Command::new(id, label, run).transparent();
    vec![
        button("hatch.pick_points", "Pick Points", |s| {
            s.hatch_tab(HatchTabEdit::PickPoints)
        })
        .when(AppState::hatch_tab_ready)
        .checked(|s| s.hatch_stage() == Stage::Picking),
        button("hatch.select", "Select Objects", |s| {
            s.hatch_tab(HatchTabEdit::SelectObjects)
        })
        .when(AppState::hatch_tab_ready)
        .checked(|s| s.hatch_stage() == Stage::Selecting),
        button("hatch.set_origin", "Set Origin", |s| {
            s.hatch_tab(HatchTabEdit::Origin)
        })
        .when(|s| s.hatch_tab_ready() && s.hatch_origin_applies()),
        button("hatch.finish", "Finish", |s| {
            s.hatch_tab(HatchTabEdit::Close)
        })
        .when(AppState::hatch_tab_ready),
    ]
}
