//! What the app draws in the slots of the Hatch Creation tab
//! (`ribbon_def/hatch.rs`): the pattern gallery (`hatch_gallery.rs`), the
//! Properties fields and the Options. They show HATCH's remembered settings
//! and turn a change into a [`HatchTabEdit`]; nothing changes the drawing
//! here. They are greyed while HATCH asks something else (a point for the
//! origin, objects to select).
//!
//! A value is typed (Enter or leaving the field applies it) or stepped by 1
//! with the mouse wheel over the field. The angle is shown, typed and stepped
//! in the drawing's angle units; beside it, four buttons give 0, 45, 90 and
//! 135 degrees, each drawn as a line at its angle.

use eframe::egui::{self, pos2, vec2, Align2, FontId, Id, Rect, Sense, Stroke, Ui};
use loricad_core::hatch::HatchStyle;
use loricad_ui::Theme;
use rust_i18n::t;

use crate::coordinates::Reading;
use crate::hatch_memory::{FillChoice, Memory};
use crate::hatch_tab::HatchTabEdit;
use crate::ribbon_def::{HATCH_OPTIONS, HATCH_PROPERTIES, PATTERN_GALLERY};
use crate::state::AppState;

const ROW_H: f32 = 22.0;
const LABEL_W: f32 = 52.0;
const FIELD_W: f32 = 58.0;
/// Side of an angle button.
const TURN_W: f32 = 20.0;
/// The angles of the buttons beside the angle field, in degrees.
const TURNS: [f64; 4] = [0.0, 45.0, 90.0, 135.0];

/// Draw the control of a Hatch Creation slot; returns the change made.
pub fn show(
    ui: &mut Ui,
    theme: &Theme,
    id: Id,
    slot: &str,
    state: &AppState,
) -> Option<HatchTabEdit> {
    if !state.hatching() {
        return None;
    }
    if !state.hatch_tab_ready() {
        ui.disable();
    }
    let memory = state.defaults().hatch.get();
    match slot {
        PATTERN_GALLERY => crate::hatch_gallery::show(ui, theme, id, &memory.fill),
        HATCH_PROPERTIES => properties(ui, theme, id, &memory, &state.reading()),
        HATCH_OPTIONS => options(ui, theme, id, &memory),
        _ => None,
    }
}

/// The rectangle of row `row` (from 0) of the slot, `left` in from its edge
/// and `width` wide.
fn row_rect(area: Rect, row: usize, left: f32, width: f32) -> Rect {
    let top = area.top() + 2.0 + row as f32 * (ROW_H + 1.0);
    Rect::from_min_size(pos2(area.left() + left, top), vec2(width, ROW_H))
}

fn label(ui: &Ui, theme: &Theme, row: usize, text: &str) {
    let rect = row_rect(ui.max_rect(), row, 0.0, LABEL_W);
    let color = if ui.is_enabled() {
        theme.colors.text_weak
    } else {
        theme.colors.text_disabled
    };
    ui.painter().text(
        pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(11.5),
        color,
    );
}

/// A number typed, or stepped by `step` with the wheel. `show` writes it and
/// `read` reads it; a value `read` refuses changes nothing.
fn number(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    value: f64,
    step: f64,
    show: &dyn Fn(f64) -> String,
    read: &dyn Fn(&str) -> Option<f64>,
) -> Option<f64> {
    let (text_id, wanted_id) = (id.with("text"), id.with("wanted"));
    // The value asked for and not yet taken by HATCH is shown meanwhile.
    let wanted = ui.data(|d| d.get_temp::<f64>(wanted_id));
    let base = wanted.filter(|w| *w != value).unwrap_or(value);
    let mut text = ui
        .data(|d| d.get_temp::<String>(text_id))
        .unwrap_or_else(|| show(base));
    let field = egui::TextEdit::singleline(&mut text)
        .margin(egui::Margin::symmetric(4, 2))
        .font(FontId::proportional(11.5));
    let response = ui.put(rect, field);
    let mut made = None;
    if response.lost_focus() {
        made = read(&text).filter(|v| *v != base);
    }
    if response.hovered() && ui.is_enabled() {
        let wheel: f32 = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                    _ => None,
                })
                .sum()
        });
        if wheel != 0.0 {
            let next = base + step * f64::from(wheel.signum());
            // Only a value the field would take (a scale stays positive).
            made = Some(next).filter(|v| read(&show(*v)).is_some());
            if let Some(v) = made {
                text = show(v);
            }
        }
    }
    if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(text_id, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(text_id));
    }
    match made {
        Some(v) => ui.data_mut(|d| {
            d.insert_temp(wanted_id, v);
        }),
        None if wanted == Some(value) => ui.data_mut(|d| d.remove::<f64>(wanted_id)),
        None => {}
    }
    made
}

/// A plain number: what a scale or spacing is typed as (a comma is taken
/// for a decimal point); only a positive one is kept.
fn positive(text: &str) -> Option<f64> {
    let value: f64 = text.trim().replace(',', ".").parse().ok()?;
    (value.is_finite() && value > 0.0).then_some(value)
}

/// As short as it can be written: `1`, `0.5`, `2.25`.
fn plain(value: f64) -> String {
    let text = format!("{:.6}", value);
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn properties(
    ui: &mut Ui,
    theme: &Theme,
    id: Id,
    memory: &Memory,
    reading: &Reading,
) -> Option<HatchTabEdit> {
    let area = ui.max_rect();
    let field = |row| row_rect(area, row, LABEL_W, FIELD_W);
    let mut edit = None;
    let length = |ui: &mut Ui, row, key: &str, value: f64| {
        let made = number(ui, field(row), id.with(key), value, 1.0, &plain, &positive);
        made.filter(|v| *v > 0.0)
    };
    match memory.fill {
        FillChoice::Solid => {
            label(ui, theme, 0, &t!("Solid fill"));
            return None;
        }
        FillChoice::Named(_) => {
            label(ui, theme, 0, &t!("Scale"));
            if let Some(v) = length(ui, 0, "scale", memory.scale) {
                edit = Some(HatchTabEdit::Scale(v));
            }
        }
        FillChoice::UserDefined => {
            label(ui, theme, 0, &t!("Spacing"));
            if let Some(v) = length(ui, 0, "spacing", memory.spacing) {
                edit = Some(HatchTabEdit::Spacing(v));
            }
            let mut double = memory.double;
            let place = row_rect(ui.max_rect(), 2, 0.0, LABEL_W + FIELD_W);
            if check(ui, place, &mut double, &t!("Double")) {
                edit = Some(HatchTabEdit::Double(double));
            }
        }
    }
    label(ui, theme, 1, &t!("Angle"));
    let step = reading.turn("1").unwrap_or(1f64.to_radians());
    let show = |a: f64| reading.show_turn(a);
    let read = |text: &str| reading.turn(text);
    if let Some(a) = number(
        ui,
        field(1),
        id.with("angle"),
        memory.angle,
        step,
        &show,
        &read,
    ) {
        edit = Some(HatchTabEdit::Angle(a));
    }
    for (i, degrees) in TURNS.into_iter().enumerate() {
        let left = LABEL_W + FIELD_W + 4.0 + i as f32 * (TURN_W + 2.0);
        let rect = row_rect(ui.max_rect(), 1, left, TURN_W);
        let angle = degrees.to_radians();
        let on = (memory.angle - angle).abs() < 1e-9;
        if turn_button(
            ui,
            theme,
            rect,
            id.with(("turn", i)),
            angle,
            on,
            &show(angle),
        ) {
            edit = Some(HatchTabEdit::Angle(angle));
        }
    }
    edit
}

/// A button drawn as a short line at `angle`; returns whether it was clicked.
fn turn_button(
    ui: &mut Ui,
    theme: &Theme,
    rect: Rect,
    id: Id,
    angle: f64,
    on: bool,
    tip: &str,
) -> bool {
    let c = &theme.colors;
    let response = ui.interact(rect, id, Sense::click()).on_hover_text(tip);
    let enabled = ui.is_enabled();
    if on {
        ui.painter()
            .rect_filled(rect, 2.0, c.accent.gamma_multiply(0.3));
    } else if response.hovered() && enabled {
        ui.painter().rect_filled(rect, 2.0, c.hover);
    }
    ui.painter().rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0, c.border),
        egui::StrokeKind::Inside,
    );
    let half = (rect.width() / 2.0 - 4.0) as f64;
    let (dx, dy) = ((angle.cos() * half) as f32, (angle.sin() * half) as f32);
    let ink = match (enabled, on) {
        (false, _) => c.text_disabled,
        (true, true) => c.accent_text,
        (true, false) => c.text,
    };
    let center = rect.center();
    ui.painter().line_segment(
        [
            pos2(center.x - dx, center.y + dy),
            pos2(center.x + dx, center.y - dy),
        ],
        Stroke::new(1.5, ink),
    );
    response.clicked()
}

/// A check box at the left of `place`; returns whether it was changed.
fn check(ui: &mut Ui, place: Rect, on: &mut bool, text: &str) -> bool {
    let left = egui::Layout::left_to_right(egui::Align::Center);
    let mut row = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(left));
    row.checkbox(on, text).changed()
}

/// The island styles, as shown.
fn style_name(style: HatchStyle) -> std::borrow::Cow<'static, str> {
    match style {
        HatchStyle::Normal => t!("Normal"),
        HatchStyle::Outer => t!("Outer"),
        HatchStyle::Ignore => t!("Ignore"),
    }
}

fn options(ui: &mut Ui, theme: &Theme, id: Id, memory: &Memory) -> Option<HatchTabEdit> {
    let mut edit = None;
    let mut associative = memory.associative;
    let place = row_rect(ui.max_rect(), 0, 0.0, ui.max_rect().width());
    if check(ui, place, &mut associative, &t!("Associative")) {
        edit = Some(HatchTabEdit::Associative(associative));
    }
    label(ui, theme, 1, &t!("Islands"));
    let width = ui.max_rect().width() - LABEL_W;
    let place = row_rect(ui.max_rect(), 1, LABEL_W, width);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(place));
    let current = style_name(memory.style);
    loricad_ui::widgets::dropdown(
        &mut child,
        theme,
        id.with("islands"),
        &current,
        width - 24.0,
        |ui| {
            for style in [HatchStyle::Normal, HatchStyle::Outer, HatchStyle::Ignore] {
                if ui
                    .selectable_label(memory.style == style, style_name(style))
                    .clicked()
                    && memory.style != style
                {
                    edit = Some(HatchTabEdit::Style(style));
                }
            }
        },
    );
    edit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scale_is_a_positive_number_with_a_point_or_a_comma() {
        assert_eq!(positive("2"), Some(2.0));
        assert_eq!(positive(" 1,5 "), Some(1.5));
        assert_eq!(positive("0.25"), Some(0.25));
        assert_eq!(positive("0"), None);
        assert_eq!(positive("-1"), None);
        assert_eq!(positive("abc"), None);
        assert_eq!(plain(1.0), "1");
        assert_eq!(plain(0.5), "0.5");
        assert_eq!(plain(2.25), "2.25");
    }
}
