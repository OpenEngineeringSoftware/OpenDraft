//! The pattern gallery of the Hatch Creation tab: one row of pictures as
//! wide as the ribbon leaves room for, the chosen one outlined, and a button
//! at its end that opens every pattern in a larger list under the ribbon,
//! with their names and a filter. Choosing a pattern closes the list.

use eframe::egui::{self, pos2, vec2, Align2, FontId, Id, Rect, Sense, Stroke, Ui};
use loricad_core::hatch::builtin;
use loricad_ui::{icons, Theme};
use rust_i18n::t;

use crate::hatch_memory::FillChoice;
use crate::hatch_tab::HatchTabEdit;
use crate::hatch_thumbs;

/// Side of a picture in the ribbon row.
const SWATCH: f32 = 40.0;
const GAP: f32 = 4.0;
/// Width of the button that opens the list.
const MORE_W: f32 = 16.0;
/// Side of a picture in the list, and how many a row holds.
const BIG: f32 = 64.0;
const PER_ROW: usize = 5;

/// One choice of the gallery.
pub struct Entry {
    /// As typed at the pattern prompt.
    pub name: String,
    pub fill: FillChoice,
    pub description: String,
}

/// SOLID, USER, then the patterns of the catalog.
pub fn entries() -> Vec<Entry> {
    let mut all = vec![
        Entry {
            name: "SOLID".into(),
            fill: FillChoice::Solid,
            description: t!("Solid fill").into_owned(),
        },
        Entry {
            name: "USER".into(),
            fill: FillChoice::UserDefined,
            description: t!("Parallel lines, by spacing").into_owned(),
        },
    ];
    all.extend(builtin().patterns.iter().map(|p| Entry {
        name: p.name.to_uppercase(),
        fill: FillChoice::Named(p.name.to_uppercase()),
        description: p.description.clone(),
    }));
    all
}

/// The indexes of `entries` the row shows when it holds `room` pictures:
/// the first ones, with the chosen one in the last place if it would not be
/// seen otherwise.
pub fn shown(entries: &[Entry], chosen: &FillChoice, room: usize) -> Vec<usize> {
    let mut shown: Vec<usize> = (0..entries.len().min(room)).collect();
    let at = entries.iter().position(|e| &e.fill == chosen);
    if let (Some(at), Some(last)) = (at, shown.last_mut()) {
        if at >= room {
            *last = at;
        }
    }
    shown
}

/// Whether `entry` is kept by the filter `text` (in its name or description).
pub fn matches(entry: &Entry, text: &str) -> bool {
    let text = text.trim().to_lowercase();
    text.is_empty()
        || entry.name.to_lowercase().contains(&text)
        || entry.description.to_lowercase().contains(&text)
}

/// One picture, outlined when chosen; returns whether it was clicked.
fn picture(ui: &mut Ui, theme: &Theme, rect: Rect, entry: &Entry, chosen: bool) -> bool {
    let c = &theme.colors;
    let response = ui
        .interact(
            rect,
            ui.scope_id().with(("hatch_picture", &entry.name)),
            Sense::click(),
        )
        .on_hover_text(format!("{}\n{}", entry.name, entry.description));
    let enabled = ui.is_enabled();
    ui.painter().rect_filled(rect, 2.0, c.input_bg);
    let ink = if enabled { c.text } else { c.text_disabled };
    hatch_thumbs::paint(ui.painter(), rect.shrink(3.0), &entry.fill, ink);
    let border = if chosen {
        Stroke::new(2.0, c.accent)
    } else if response.hovered() && enabled {
        Stroke::new(1.0, c.border_strong)
    } else {
        Stroke::new(1.0, c.border)
    };
    ui.painter()
        .rect_stroke(rect, 2.0, border, egui::StrokeKind::Inside);
    response.clicked()
}

/// The row in the ribbon slot `ui.max_rect()`, and the list when it is open.
pub fn show(ui: &mut Ui, theme: &Theme, id: Id, chosen: &FillChoice) -> Option<HatchTabEdit> {
    let all = entries();
    let rect = ui.max_rect();
    let room = ((rect.width() - MORE_W - GAP) / (SWATCH + GAP))
        .floor()
        .max(1.0) as usize;
    let top = rect.center().y - SWATCH / 2.0;
    let mut edit = None;
    for (slot, index) in shown(&all, chosen, room).into_iter().enumerate() {
        let left = rect.left() + slot as f32 * (SWATCH + GAP);
        let place = Rect::from_min_size(pos2(left, top), vec2(SWATCH, SWATCH));
        let entry = &all[index];
        if picture(ui, theme, place, entry, &entry.fill == chosen) {
            edit = Some(HatchTabEdit::Pattern(entry.name.clone()));
        }
    }
    let more = Rect::from_min_size(pos2(rect.right() - MORE_W, top), vec2(MORE_W, SWATCH));
    let open_id = id.with("open");
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    let response = ui
        .interact(more, id.with("more"), Sense::click())
        .on_hover_text(t!("All patterns"));
    let c = &theme.colors;
    if response.hovered() || open {
        ui.painter().rect_filled(more, 2.0, c.hover);
    }
    ui.painter().rect_stroke(
        more,
        2.0,
        Stroke::new(1.0, c.border),
        egui::StrokeKind::Inside,
    );
    loricad_ui::icon_set::paint(
        ui.painter(),
        more.center(),
        Align2::CENTER_CENTER,
        icons::DROPDOWN_ARROW,
        14.0,
        if ui.is_enabled() {
            c.text
        } else {
            c.text_disabled
        },
    );
    if response.clicked() {
        open = !open;
    }
    if open && ui.is_enabled() {
        let (picked, still_open) = list(
            ui,
            theme,
            id,
            pos2(rect.left(), rect.bottom() + 6.0),
            &all,
            chosen,
        );
        open = still_open && picked.is_none();
        edit = picked.or(edit);
    } else {
        open = false;
    }
    ui.data_mut(|d| d.insert_temp(open_id, open));
    edit
}

/// The list of every pattern, under the ribbon at `at`. Returns the pattern
/// picked and whether the list stays open.
fn list(
    ui: &mut Ui,
    theme: &Theme,
    id: Id,
    at: egui::Pos2,
    all: &[Entry],
    chosen: &FillChoice,
) -> (Option<HatchTabEdit>, bool) {
    let c = &theme.colors;
    let filter_id = id.with("filter");
    let mut filter = ui.data(|d| d.get_temp::<String>(filter_id).unwrap_or_default());
    let width = PER_ROW as f32 * (BIG + 3.0 * GAP) + 2.0 * GAP;
    let area = egui::Area::new(id.with("list"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(c.ribbon_bg)
                .stroke(Stroke::new(1.0, c.border_strong))
                .inner_margin(8)
                .show(ui, |ui| {
                    ui.set_width(width);
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut filter)
                            .hint_text(t!("Filter patterns"))
                            .desired_width(f32::INFINITY),
                    );
                    if ui.memory(|m| m.focused().is_none()) {
                        field.request_focus();
                    }
                    ui.add_space(6.0);
                    let kept: Vec<&Entry> = all.iter().filter(|e| matches(e, &filter)).collect();
                    if kept.is_empty() {
                        ui.label(t!("No pattern has that name."));
                    }
                    let mut picked = None;
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .show(ui, |ui| {
                            for row in kept.chunks(PER_ROW) {
                                ui.horizontal(|ui| {
                                    for entry in row {
                                        if cell(ui, theme, entry, &entry.fill == chosen) {
                                            picked =
                                                Some(HatchTabEdit::Pattern(entry.name.clone()));
                                        }
                                    }
                                });
                                ui.add_space(GAP);
                            }
                        });
                    picked
                })
                .inner
        });
    ui.data_mut(|d| d.insert_temp(filter_id, filter));
    let outside = ui.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !area.response.rect.contains(p))
    });
    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
    (area.inner, !outside && !escape)
}

/// A picture of the list with its name under it.
fn cell(ui: &mut Ui, theme: &Theme, entry: &Entry, chosen: bool) -> bool {
    let size = vec2(BIG + 3.0 * GAP, BIG + 18.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let picture_rect = Rect::from_min_size(rect.min + vec2(1.5 * GAP, 0.0), vec2(BIG, BIG));
    let clicked = picture(ui, theme, picture_rect, entry, chosen);
    let color = if chosen {
        theme.colors.accent_text
    } else {
        theme.colors.text
    };
    ui.painter().text(
        pos2(rect.center().x, picture_rect.bottom() + 9.0),
        Align2::CENTER_CENTER,
        &entry.name,
        FontId::proportional(11.0),
        color,
    );
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(entries: &[Entry], at: &[usize]) -> Vec<String> {
        at.iter().map(|&i| entries[i].name.clone()).collect()
    }

    #[test]
    fn solid_and_user_come_first_then_every_pattern() {
        let all = entries();
        assert_eq!(all[0].fill, FillChoice::Solid);
        assert_eq!(all[1].fill, FillChoice::UserDefined);
        assert_eq!(all.len(), 2 + builtin().patterns.len());
    }

    #[test]
    fn the_chosen_pattern_is_always_in_the_row() {
        let all = entries();
        let last = all.last().map(|e| e.fill.clone()).unwrap();
        let row = shown(&all, &last, 3);
        assert_eq!(row.len(), 3);
        assert_eq!(names(&all, &row)[..2], ["SOLID", "USER"]);
        assert_eq!(row[2], all.len() - 1);
        // Already seen: the row is left as it is.
        assert_eq!(shown(&all, &FillChoice::Solid, 3), [0, 1, 2]);
        // Room for all of them.
        assert_eq!(shown(&all, &last, 100).len(), all.len());
    }

    #[test]
    fn the_filter_looks_at_names_and_descriptions() {
        let all = entries();
        let kept = |text: &str| -> Vec<String> {
            all.iter()
                .filter(|e| matches(e, text))
                .map(|e| e.name.clone())
                .collect()
        };
        assert_eq!(kept("").len(), all.len());
        assert_eq!(kept("ansi3"), ["ANSI31", "ANSI32", "ANSI37"]);
        assert_eq!(kept("steel"), ["ANGLE", "ANSI32"]);
        assert!(kept("nothing like this").is_empty());
    }
}
