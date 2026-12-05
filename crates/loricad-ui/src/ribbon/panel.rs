//! A panel of the ribbon: its buttons in columns, its title under them, and the
//! flyout of the items it keeps behind its title.

use egui::{pos2, vec2, Align2, FontId, Frame, Rect, Sense, Stroke, Ui};

use super::buttons::{icon_button, large_button, paint_hover, stack, text_width};
use super::{
    rows, split, tr, Column, Ctx, Panel, RibbonState, FLY_BTN, LABEL_SIZE, LARGE_H, PANEL_TITLE_H,
};

/// The panel title centered in `rect`, with the flyout arrow beside it when
/// the panel is expandable. Returns true when the bar is clicked.
pub(super) fn title_bar(ui: &mut Ui, cx: &Ctx, panel: &Panel, rect: Rect, open: bool) -> bool {
    let expandable = !panel.extra.is_empty();
    let response = ui.interact(
        rect,
        ui.scope_id().with(("ribbon_title", panel.title, open)),
        if expandable {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if expandable && (open || response.hovered()) {
        paint_hover(ui, cx.theme, &response, rect, open);
    }
    let arrow_w = if expandable { 14.0 } else { 0.0 };
    let title = tr(panel.title);
    let title_w = text_width(ui, &title, LABEL_SIZE - 1.0);
    let left = rect.center().x - (title_w + arrow_w) / 2.0;
    let color = cx.theme.colors.text_weak;
    let painter = ui.painter();
    painter.text(
        pos2(left, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(LABEL_SIZE - 1.0),
        color,
    );
    if expandable {
        crate::icon_set::paint(
            painter,
            pos2(left + title_w + 8.0, rect.center().y),
            Align2::CENTER_CENTER,
            if open {
                crate::icons::RIBBON_PANEL_CLOSE
            } else {
                crate::icons::RIBBON_PANEL_OPEN
            },
            10.0,
            color,
        );
    }
    expandable && response.clicked()
}

pub(super) fn panel_body(
    ui: &mut Ui,
    cx: &Ctx,
    panel: &Panel,
    id: (usize, usize),
    state: &mut RibbonState,
    slots: &mut Vec<(&'static str, Rect)>,
) -> (Option<&'static str>, f32) {
    let c = &cx.theme.colors;
    let mut clicked = None;
    let open = &mut state.open_panel;
    let picks = &mut state.split_picks;
    let is_open = *open == Some(id);
    let mut title_rect = Rect::NOTHING;
    let mut toggled = false;
    let panel_rect = ui
        .vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(1.0, 0.0);
            let row = ui.horizontal_top(|ui| {
                // Every panel is as tall as a large button, whatever it holds.
                ui.set_min_height(LARGE_H);
                for column in &panel.columns {
                    let hit = match column {
                        Column::Large(item) => large_button(ui, cx, item),
                        Column::LargeSplit(s) => split::large(ui, cx, s, picks),
                        Column::Stack(items) => ui.vertical(|ui| stack(ui, cx, items)).inner,
                        Column::Rows(rows) => {
                            ui.vertical(|ui| rows::show(ui, cx, rows, picks, slots))
                                .inner
                        }
                        Column::Slot { id, width } | Column::Stretch { id, width } => {
                            let grow = matches!(column, Column::Stretch { .. });
                            let width = if grow { width + cx.spare } else { *width };
                            let size = vec2(width, LARGE_H);
                            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                            slots.push((*id, rect.shrink2(vec2(2.0, 1.0))));
                            None
                        }
                    };
                    if hit.is_some() {
                        clicked = hit;
                    }
                }
            });

            // Panel title, centered under the buttons.
            let arrow_w = if panel.extra.is_empty() { 0.0 } else { 14.0 };
            let title_w = text_width(ui, &tr(panel.title), LABEL_SIZE - 1.0);
            let width = row.response.rect.width().max(title_w + arrow_w + 10.0);
            let (rect, _) = ui.allocate_exact_size(vec2(width, PANEL_TITLE_H), Sense::hover());
            title_rect = rect;
            if !is_open {
                toggled = title_bar(ui, cx, panel, rect, false);
            }
        })
        .response
        .rect;

    if is_open {
        // The flyout covers the title and carries it at its bottom edge.
        let per_row = ((title_rect.width() - 8.0) / FLY_BTN).floor().max(1.0) as usize;
        let area = egui::Area::new(egui::Id::unique(("ribbon_panel_extra", id)))
            .order(egui::Order::Foreground)
            .fixed_pos(title_rect.left_top())
            .show(ui.ctx(), |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                Frame::new()
                    .fill(c.ribbon_bg)
                    .stroke(Stroke::new(1.0_f32, c.border))
                    .show(ui, |ui| {
                        ui.set_width(title_rect.width());
                        let mut hit = None;
                        ui.add_space(4.0);
                        for chunk in panel.extra.chunks(per_row) {
                            ui.horizontal(|ui| {
                                ui.add_space(4.0);
                                for item in chunk {
                                    let size = vec2(FLY_BTN, FLY_BTN);
                                    if icon_button(ui, cx, item, size, 16.0) {
                                        hit = Some(item.command);
                                    }
                                }
                            });
                        }
                        ui.add_space(2.0);
                        let (rect, _) = ui.allocate_exact_size(
                            vec2(title_rect.width(), PANEL_TITLE_H),
                            Sense::hover(),
                        );
                        toggled = title_bar(ui, cx, panel, rect, true);
                        hit
                    })
                    .inner
            });
        if let Some(command) = area.inner {
            clicked = Some(command);
            *open = None;
        }
        let pressed_outside = ui.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !area.response.rect.contains(p))
        });
        if pressed_outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            *open = None;
        }
    }
    if toggled {
        *open = if is_open { None } else { Some(id) };
    }

    (clicked, panel_rect.height())
}
