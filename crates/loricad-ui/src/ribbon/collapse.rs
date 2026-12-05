//! The ribbon in a window too narrow for its tab: panels give way one at a
//! time, each becoming a single button (its icon, its title and an arrow)
//! that opens the whole panel in a flyout. Widening the window brings them
//! back; the choice is made afresh every frame.

use egui::{pos2, vec2, Align2, FontId, Frame, Margin, Rect, Sense, Stroke, Ui};

use super::buttons::{paint_hover, text_width};
use super::panel::panel_body;
use super::{
    tr, Column, Ctx, Panel, RibbonOutput, RibbonState, ICON_LARGE, LABEL_SIZE, LARGE_GAP, LARGE_H,
    LARGE_PAD, LARGE_W, PANEL_TITLE_H,
};

/// Space a panel takes beside its buttons: before and after its divider, and
/// the divider.
pub(super) const DIVIDER_W: f32 = 9.0;
/// Room for the arrow after the title of a collapsed panel.
const ARROW_W: f32 = 14.0;
/// Panels in a flyout of a collapsed panel are told apart from the panels
/// shown in the row by this added to their tab number, so that the flyout of
/// an expandable panel inside one does not close the one it is in.
pub(super) const IN_FLYOUT: usize = 1000;

/// The order panels collapse in: the titles in `first`, in that order, then
/// the others from the right. Indexes of `titles`.
pub(super) fn order(titles: &[&str], first: &[&str]) -> Vec<usize> {
    let named = first
        .iter()
        .filter_map(|name| titles.iter().position(|t| t == name));
    let mut order: Vec<usize> = Vec::new();
    for index in named.chain((0..titles.len()).rev()) {
        if !order.contains(&index) {
            order.push(index);
        }
    }
    order
}

/// Which panels are collapsed to fit `available`: panels of `order` are taken
/// in turn until what is left fits. `full` and `small` are the width of each
/// panel as it is and collapsed.
pub(super) fn plan(full: &[f32], small: &[f32], order: &[usize], available: f32) -> Vec<bool> {
    let mut collapsed = vec![false; full.len()];
    let mut total: f32 = full.iter().sum();
    for &index in order {
        if total <= available {
            break;
        }
        if small[index] < full[index] {
            total -= full[index] - small[index];
            collapsed[index] = true;
        }
    }
    collapsed
}

/// Width of the button a collapsed panel becomes.
pub(super) fn button_width(ui: &Ui, panel: &Panel) -> f32 {
    let title = text_width(ui, &tr(panel.title), LABEL_SIZE);
    (title + ARROW_W + LARGE_PAD).max(LARGE_W)
}

/// The icon of the first button in a panel.
fn icon_of(panel: &Panel) -> char {
    use super::Cell;
    for column in &panel.columns {
        let item = match column {
            Column::Large(item) => Some(item),
            Column::LargeSplit(split) => split.items.first(),
            Column::Stack(items) => items.first(),
            Column::Rows(rows) => rows.iter().flatten().find_map(|cell| match cell {
                Cell::Button(item) | Cell::Icon(item) => Some(item),
                Cell::Split(split) | Cell::IconSplit(split) => split.items.first(),
                Cell::Slot { .. } => None,
            }),
            Column::Slot { .. } | Column::Stretch { .. } => None,
        };
        if let Some(item) = item {
            return item.icon;
        }
    }
    crate::icons::RIBBON_PANEL_OPEN
}

/// The button of a collapsed panel; `open` while its flyout is. Returns
/// where it is and whether it was clicked.
pub(super) fn button(ui: &mut Ui, cx: &Ctx, panel: &Panel, open: bool) -> (Rect, bool) {
    let width = button_width(ui, panel);
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, LARGE_H + PANEL_TITLE_H), Sense::click());
    paint_hover(ui, cx.theme, &response, rect, open);
    let color = cx.theme.colors.text;
    let block_h = ICON_LARGE + LARGE_GAP + super::LABEL_LINE_H;
    let top = rect.top() + ((rect.height() - block_h) / 2.0).max(0.0);
    let painter = ui.painter();
    crate::icon_set::paint(
        painter,
        pos2(rect.center().x, top + ICON_LARGE / 2.0),
        Align2::CENTER_CENTER,
        icon_of(panel),
        ICON_LARGE,
        color,
    );
    let title = tr(panel.title);
    let title_w = text_width(ui, &title, LABEL_SIZE);
    let left = rect.center().x - (title_w + ARROW_W) / 2.0;
    let y = top + ICON_LARGE + LARGE_GAP;
    let painter = ui.painter();
    painter.text(
        pos2(left, y),
        Align2::LEFT_TOP,
        title,
        FontId::proportional(LABEL_SIZE),
        color,
    );
    crate::icon_set::paint(
        painter,
        pos2(left + title_w + 8.0, y + super::LABEL_LINE_H / 2.0),
        Align2::CENTER_CENTER,
        crate::icons::RIBBON_PANEL_OPEN,
        10.0,
        color,
    );
    let clicked = response.on_hover_text(tr(panel.title)).clicked();
    (rect, clicked)
}

/// A collapsed panel: its button, and under it the whole panel while the
/// button is pressed. Returns how tall the button is.
pub(super) fn shown(
    ui: &mut Ui,
    cx: &Ctx,
    panel: &Panel,
    id: (usize, usize),
    state: &mut RibbonState,
    out: &mut RibbonOutput,
) -> f32 {
    let open = state.open_collapsed == Some(id);
    let (rect, clicked) = button(ui, cx, panel, open);
    if clicked {
        state.open_collapsed = if open { None } else { Some(id) };
    }
    if state.open_collapsed == Some(id) {
        flyout(ui, cx, panel, (id, rect), state, out);
    }
    rect.height()
}

fn flyout(
    ui: &mut Ui,
    cx: &Ctx,
    panel: &Panel,
    (id, button): ((usize, usize), Rect),
    state: &mut RibbonState,
    out: &mut RibbonOutput,
) {
    let c = &cx.theme.colors;
    let inside = (id.0 + IN_FLYOUT, id.1);
    let area = egui::Area::new(egui::Id::unique(("ribbon_collapsed", id)))
        .order(egui::Order::Foreground)
        .fixed_pos(button.left_bottom())
        .show(ui.ctx(), |ui| {
            Frame::new()
                .fill(c.ribbon_bg)
                .stroke(Stroke::new(1.0_f32, c.border))
                .inner_margin(Margin::same(4))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    let slots = &mut out.flyout_slots;
                    ui.horizontal_top(|ui| panel_body(ui, cx, panel, inside, state, slots).0)
                        .inner
                })
                .inner
        });
    out.flyout_layer = Some(area.response.layer_id);
    if let Some(command) = area.inner {
        out.clicked = Some(command);
        state.open_collapsed = None;
    }
    // The flyout of an expandable panel inside it, and a list a control in it
    // has open, reach outside it without ending it.
    let reaching = state.open_panel == Some(inside) || ui.ctx().any_popup_open();
    let pressed_outside = ui.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !area.response.rect.contains(p) && !button.contains(p))
    });
    let escaped = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if (pressed_outside && !reaching) || escaped {
        state.open_collapsed = None;
    }
    if state.open_collapsed.is_none() && state.open_panel == Some(inside) {
        state.open_panel = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_collapse_from_the_right_unless_named() {
        let titles = ["Draw", "Modify", "Layers", "Clipboard"];
        assert_eq!(order(&titles, &[]), [3, 2, 1, 0]);
        assert_eq!(order(&titles, &["Clipboard", "Draw"]), [3, 0, 2, 1]);
        assert_eq!(order(&titles, &["Nothing", "Layers"]), [2, 3, 1, 0]);
    }

    #[test]
    fn nothing_collapses_while_it_fits_and_the_fewest_do_when_it_does_not() {
        let (full, small) = ([100.0, 100.0, 100.0], [40.0, 40.0, 40.0]);
        let order = [2, 1, 0];
        assert_eq!(plan(&full, &small, &order, 300.0), [false; 3]);
        assert_eq!(plan(&full, &small, &order, 260.0), [false, false, true]);
        assert_eq!(plan(&full, &small, &order, 200.0), [false, true, true]);
        assert_eq!(plan(&full, &small, &order, 50.0), [true; 3]);
    }

    #[test]
    fn a_panel_no_wider_than_its_button_is_left_alone() {
        let plan = plan(&[30.0, 100.0], &[40.0, 40.0], &[0, 1], 60.0);
        assert_eq!(plan, [false, true]);
    }
}
