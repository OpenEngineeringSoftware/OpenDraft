//! The fixed chrome around the dock: title bar, ribbon, document tabs and
//! status bar.

use eframe::egui;
use loricad_core::units::format_length;
use loricad_ui::widgets;
use loricad_ui::{document_tabs, DocumentTabEvent};
use rust_i18n::t;

use super::command_source::Source;
use super::update_notice::update_notice;
use super::{LoriCADApp, QUICK_ACCESS};
use crate::state::AppState;

const READOUT_WIDTH: f32 = 165.0;

/// The state of the drawing and the space edited, for a kept count.
type CountKey = ((u64, u64), Option<loricad_core::LayoutId>);

impl LoriCADApp {
    /// How many objects the space being edited holds, counted once for each
    /// state of the drawing: counting walks every object, which the status bar
    /// cannot afford in each frame of a big drawing.
    fn object_count(&self, ctx: &egui::Context) -> usize {
        let doc = &self.state.docs[self.state.active];
        let key = (
            doc.session.draw_token(),
            doc.session.document().active_layout(),
        );
        let id = egui::Id::unique("status_object_count");
        let kept: Option<(CountKey, usize)> = ctx.data(|d| d.get_temp(id));
        if let Some((_, count)) = kept.filter(|(k, _)| *k == key) {
            return count;
        }
        let count = doc.session.document().len_here();
        ctx.data_mut(|d| d.insert_temp(id, (key, count)));
        count
    }

    /// The tab strip, which also holds the app menu button and the quick
    /// access toolbar before the tabs and the title notice at its right end,
    /// then the ribbon under it.
    pub(super) fn ribbon(&mut self, root: &mut egui::Ui) {
        let ctx = &root.ctx().clone();
        // The Block Editor, layouts and HATCH bring a tab of their own.
        use crate::ribbon_def::{has_hatch_tab, ribbon_for, tab_after_change, RibbonContext};
        use crate::ribbon_def::{tab_after_hatch, with_hatch_tab};
        let context = RibbonContext::of(&self.state);
        let hatching = self.state.hatching();
        let shown = &self.ribbon;
        if context != RibbonContext::shown(shown) || hatching != has_hatch_tab(shown) {
            let next = ribbon_for(context);
            let next = if hatching { with_hatch_tab(next) } else { next };
            let active = self.ribbon_state.active_tab;
            let otherwise = tab_after_change(active, &self.ribbon, &next, context);
            let before = &mut self.tab_before_hatch;
            self.ribbon_state.active_tab =
                tab_after_hatch(active, otherwise, &self.ribbon, &next, before);
            self.ribbon_state.open_panel = None;
            self.ribbon_state.open_collapsed = None;
            self.ribbon = next;
        }
        let mut clicked = None;
        let mut edit = None;
        let mut quick = None;
        let mut badge = None;
        let mut go_home = false;
        let update_view = self.updates.view(
            self.state.settings.update_checks,
            crate::updates::now_secs(),
        );
        egui::Panel::top("ribbon")
            .frame(egui::Frame::NONE)
            .show(root, |ui| {
                let source = Source {
                    registry: &self.registry,
                    state: &self.state,
                    dock: &self.dock,
                    detached: &self.detached,
                };
                let out = self.ribbon.show_with(
                    ui,
                    &self.theme,
                    &mut self.ribbon_state,
                    &source,
                    (
                        &mut |ui| {
                            badge = Some(menu_button(ui));
                            quick = quick_access(ui, &self.theme, &self.registry, &self.state);
                        },
                        &mut |ui| go_home = update_notice(ui, &self.theme, &update_view),
                    ),
                );
                clicked = out.clicked;
                let slots = &out.slots;
                let inline = crate::ribbon_slots::show(ui, &self.theme, &self.state, slots, None);
                let (slots, layer) = (&out.flyout_slots, out.flyout_layer);
                let flown = crate::ribbon_slots::show(ui, &self.theme, &self.state, slots, layer);
                edit = flown.or(inline);
            });
        if let Some(edit) = edit {
            self.state.apply_slot_edit(edit);
        }
        if let Some(id) = clicked.or(quick) {
            self.run(id);
        }
        if let Some((rect, pressed)) = badge {
            if pressed {
                self.toggle_file_menu(ctx);
            }
            self.file_menu(ctx, rect);
        }
        if go_home {
            self.state.show_home();
        }
    }

    pub(super) fn document_tabs(&mut self, root: &mut egui::Ui) {
        let mut event = None;
        egui::Panel::top("document_tabs")
            .frame(
                egui::Frame::new()
                    .fill(self.theme.colors.tab_strip())
                    .inner_margin(egui::Margin {
                        left: 8,
                        right: 8,
                        top: 4,
                        bottom: 0,
                    }),
            )
            .show(root, |ui| {
                let titles: Vec<String> = self
                    .state
                    .docs
                    .iter()
                    .filter(|d| !d.placeholder)
                    .map(|d| d.tab_title())
                    .collect();
                let selected = (!self.state.home).then_some(self.state.active);
                event = document_tabs(ui, &self.theme, &titles, selected);
            });
        match event {
            Some(DocumentTabEvent::Home) => self.state.show_home(),
            Some(DocumentTabEvent::Select(i)) => self.state.show_document(i),
            Some(DocumentTabEvent::New) => self.run("file.new"),
            Some(DocumentTabEvent::Close(i)) => self.state.request_close(i),
            None => {}
        }
    }

    pub(super) fn status_bar(&mut self, root: &mut egui::Ui) {
        let mut toggled = None;
        egui::Panel::bottom("status_bar")
            .frame(
                egui::Frame::new()
                    .fill(self.theme.colors.window_bg)
                    .inner_margin(egui::Margin::symmetric(8, 3)),
            )
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    self.status_message(ui);
                    if self.state.file_work_stalled()
                        && widgets::secondary_button(ui, &self.theme, &t!("Cancel")).clicked()
                    {
                        self.state.cancel_file_work();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.coordinate_readout(ui);
                        ui.separator();
                        toggled = self.mode_toggles(ui);
                        ui.separator();
                        if !self.state.home {
                            let count = self.object_count(ui.ctx());
                            ui.label(
                                egui::RichText::new(object_count_text(count))
                                    .color(self.theme.colors.text_weak),
                            );
                        }
                    });
                });
            });
        if let Some(command) = toggled {
            self.run(command);
        }
    }

    /// What the running command asks for, otherwise the last feedback.
    fn status_message(&self, ui: &mut egui::Ui) {
        let command_status = self.state.command_status();
        let ready = t!("Ready");
        let said = crate::message_language::shown_message(&self.state);
        let message = if let Some(status) = &command_status {
            status.as_str()
        } else if self.state.message.is_empty() {
            ready.as_ref()
        } else {
            said.as_str()
        };
        // Leave room for the readout and toggles on the right; a long message
        // is cut short rather than running into them.
        let room = (ui.available_width() - READOUT_WIDTH - 360.0).max(120.0);
        ui.scope(|ui| {
            ui.set_max_width(room);
            ui.add(
                egui::Label::new(egui::RichText::new(message).color(self.theme.colors.text_weak))
                    .truncate(),
            );
        });
    }

    /// Fixed width so the toggles to its left do not jump as the readout
    /// changes length.
    fn coordinate_readout(&self, ui: &mut egui::Ui) {
        ui.allocate_ui_with_layout(
            egui::vec2(READOUT_WIDTH, ui.spacing().interact_size.y),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                ui.set_min_width(READOUT_WIDTH);
                // In the coordinate system in force, as AutoCAD shows it.
                let text = match self.state.cursor {
                    Some(p) => {
                        let reading = self.state.reading();
                        let (units, p) = (reading.units, reading.ccs.from_world(p));
                        format!(
                            "X: {}   Y: {}",
                            format_length(&units, p.x),
                            format_length(&units, p.y)
                        )
                    }
                    None => "X: ----   Y: ----".to_owned(),
                };
                ui.label(egui::RichText::new(text).color(self.theme.colors.text_weak));
            },
        );
    }

    /// "name* - LoriCAD", following the active drawing; a debug build or
    /// beta says so (`LoriCAD Dev`).
    pub(super) fn update_window_title(&mut self, ctx: &egui::Context) {
        let app = crate::profile::name();
        let title = if self.state.home {
            format!("{} - {app}", t!("Home"))
        } else {
            format!("{} - {app}", self.state.docs[self.state.active].tab_title())
        };
        if title != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
    }
}

/// "1 object", "12 objects" in the status bar.
/// The app's badge, which opens the file menu: where it is, and whether
/// it was pressed.
fn menu_button(ui: &mut egui::Ui) -> (egui::Rect, bool) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::click());
    if response.hovered() {
        let hover = ui.visuals().widgets.hovered.weak_bg_fill;
        ui.painter().rect_filled(rect, 4.0, hover);
    }
    super::badge::paint(ui.painter(), rect.shrink(3.0), ui.visuals().dark_mode);
    ui.separator();
    (rect, response.clicked())
}

/// The quick access toolbar; the command of the icon clicked.
fn quick_access(
    ui: &mut egui::Ui,
    theme: &loricad_ui::Theme,
    registry: &loricad_commands::Registry<AppState>,
    state: &AppState,
) -> Option<&'static str> {
    let mut clicked = None;
    for (icon, id) in QUICK_ACCESS {
        let enabled = registry.is_enabled(id, state);
        let tip = match registry.get(id) {
            Some(c) => match c.shortcut {
                Some(s) => format!("{} ({s})", c.label),
                None => c.label.to_owned(),
            },
            None => (*id).to_owned(),
        };
        let response = ui
            .add_enabled_ui(enabled, |ui| widgets::icon_button(ui, theme, *icon, &tip))
            .inner;
        if response.clicked() {
            clicked = Some(*id);
        }
    }
    clicked
}

fn object_count_text(count: usize) -> String {
    if count == 1 {
        t!("1 object").into_owned()
    } else {
        t!("%{count} objects", count = count).into_owned()
    }
}
