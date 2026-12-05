//! Ribbon toolbar in the AutoCAD layout: a tab strip above a body of panels.
//!
//! The ribbon is declared as data ([`Ribbon`] -> [`Tab`] -> [`Panel`] ->
//! [`Column`] -> [`Item`]); each item names a command id. [`Ribbon::show`]
//! draws it and returns the id of the command the user clicked, if any. The
//! ribbon knows nothing about what commands do: whether an item is enabled
//! and what shortcut to show come from a [`CommandSource`].
//!
//! A panel may carry `extra` items. The arrow beside its title opens a
//! flyout under the panel with those items as an icon-only grid and the title
//! along its bottom edge, as AutoCAD's expandable panels do.
//!
//! A [`Split`] button runs the item last picked from its list (the first to
//! begin with); its arrow opens the list. A [`Cell::Slot`] leaves room for a
//! control the app draws itself, such as the layer list: [`Ribbon::show`]
//! says where each slot went.
//!
//! A [`Tab`] marked `contextual` is drawn with the accent (see `tabs.rs`);
//! which tabs the ribbon holds, and which is shown when they change, is the
//! app's business.
//!
//! In a window too narrow for the tab, panels collapse one at a time to a
//! button that opens the whole panel (see `collapse.rs`).
//!
//! Not implemented yet: stages between a whole panel and a button, a gallery
//! of the ribbon's own (the app draws one in a [`Column::Slot`]), pinning an
//! expanded panel open.

use std::borrow::Cow;
use std::collections::HashMap;

use egui::{vec2, Frame, Margin, Rect, Sense, Ui};

mod buttons;
mod collapse;
mod panel;
mod rows;
mod split;
mod tabs;

use crate::Theme;

pub(super) const SMALL_ROW_H: f32 = 22.0;
/// A large button is as tall as a stack of three small ones.
pub(super) const LARGE_H: f32 = SMALL_ROW_H * 3.0;
pub(super) const ICON_LARGE: f32 = 32.0;
/// Space between a large icon and its label.
pub(super) const LARGE_GAP: f32 = 3.0;
/// Line pitch of a large button's label.
pub(super) const LABEL_LINE_H: f32 = 13.5;
pub(super) const ICON_SMALL: f32 = 14.0;
/// Total space beside a large button's widest line.
pub(super) const LARGE_PAD: f32 = 8.0;
/// Every large button is at least this wide, so they are alike; only a longer
/// label makes one wider.
pub(super) const LARGE_W: f32 = 48.0;
/// A small button: space before its icon, between icon and label, and after
/// the label.
pub(super) const SMALL_PAD: f32 = 4.0;
pub(super) const SMALL_GAP: f32 = 5.0;
pub(super) const SMALL_END: f32 = 6.0;
pub(super) const LABEL_SIZE: f32 = 11.5;
const PANEL_TITLE_H: f32 = 15.0;
/// Side of an icon-only button in a panel flyout.
pub(super) const FLY_BTN: f32 = 26.0;

/// `text` (a tab, panel or button label written in English) in the language
/// of the interface. The ribbon's data stays in English, which the app
/// matches on (tab titles, split picks); only what is drawn is translated, so
/// sizes follow the translated text. The English text is the key (#138).
pub(super) fn tr(text: &'static str) -> Cow<'static, str> {
    crate::i18n::tr(text)
}

/// A large button's label, translated, in two lines: where the translation
/// breaks it (a `\n`, for a long text), else at the first space.
pub(super) fn two_lines(text: &'static str) -> (String, String) {
    let shown = rust_i18n::t!(text);
    let (line1, line2) = shown
        .split_once('\n')
        .or_else(|| shown.split_once(' '))
        .unwrap_or((&shown, ""));
    (line1.to_owned(), line2.to_owned())
}

/// A clickable ribbon button.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    /// Command id, returned from [`Ribbon::show`] when clicked.
    pub command: &'static str,
    pub label: &'static str,
    /// Codepoint from [`crate::icons`].
    pub icon: char,
}

impl Item {
    pub const fn new(command: &'static str, label: &'static str, icon: char) -> Self {
        Self {
            command,
            label,
            icon,
        }
    }
}

/// A button with a list of items under its arrow. Its face runs the item
/// last picked from the list, the first to begin with.
#[derive(Clone, Debug)]
pub struct Split {
    /// Shown whichever item was picked; `None` shows the picked item's label.
    pub label: Option<&'static str>,
    pub items: Vec<Item>,
}

impl Split {
    /// Labelled with the item picked last, as AutoCAD's Trim/Extend.
    pub fn new(items: Vec<Item>) -> Self {
        Self { label: None, items }
    }

    /// Always labelled `label`, as AutoCAD's Paste.
    pub fn labelled(label: &'static str, items: Vec<Item>) -> Self {
        Self {
            label: Some(label),
            items,
        }
    }
}

/// One control in a row of a [`Column::Rows`].
#[derive(Clone, Debug)]
pub enum Cell {
    /// Small icon and label.
    Button(Item),
    /// Small icon alone; the label is its tooltip.
    Icon(Item),
    /// Small icon and label, with an arrow.
    Split(Split),
    /// Small icon alone, with an arrow.
    IconSplit(Split),
    /// Room `width` wide for a control the app draws, named by `id`.
    Slot { id: &'static str, width: f32 },
}

/// One column of a panel.
#[derive(Clone, Debug)]
pub enum Column {
    /// Big icon over a (up to) two-line label.
    Large(Item),
    /// Big split button: the icon runs the item, the label opens the list.
    LargeSplit(Split),
    /// Up to three small icon + label rows.
    Stack(Vec<Item>),
    /// Up to three rows of small controls.
    Rows(Vec<Vec<Cell>>),
    /// Room `width` wide and as tall as a large button, for a control the
    /// app draws, named by `id` (a gallery, a set of fields).
    Slot { id: &'static str, width: f32 },
    /// As [`Column::Slot`], at least `width` wide, and taking as well the
    /// width the tab leaves over (a gallery). One to a tab.
    Stretch { id: &'static str, width: f32 },
}

#[derive(Clone, Debug, Default)]
pub struct Panel {
    pub title: &'static str,
    pub columns: Vec<Column>,
    /// Items in the flyout under the title; none means no arrow.
    pub extra: Vec<Item>,
}

#[derive(Clone, Debug)]
pub struct Tab {
    pub title: &'static str,
    pub panels: Vec<Panel>,
    /// There only because of where the user is (the Block Editor, a layout):
    /// drawn with the accent so it stands out (see `tabs.rs`).
    pub contextual: bool,
    /// Titles of the panels that collapse first when the window is too
    /// narrow, in that order; the rest collapse from the right.
    pub collapse_first: Vec<&'static str>,
}

#[derive(Clone, Debug, Default)]
pub struct Ribbon {
    pub tabs: Vec<Tab>,
}

/// What the app draws in the tab strip: before the tabs, or at its right end.
pub type Extra<'a> = &'a mut dyn FnMut(&mut Ui);

/// Per-frame UI state the app keeps alongside its [`Ribbon`].
#[derive(Clone, Debug, Default)]
pub struct RibbonState {
    pub active_tab: usize,
    /// (tab, panel) whose flyout is open.
    pub open_panel: Option<(usize, usize)>,
    /// The item each split button last ran, by the command of its first item.
    pub split_picks: HashMap<&'static str, &'static str>,
    /// (tab, panel) whose collapsed button has its flyout open.
    pub open_collapsed: Option<(usize, usize)>,
    /// How wide each panel is when whole, by tab and panel title, as last
    /// drawn or measured; what a collapsed panel would need to come back.
    widths: HashMap<(&'static str, &'static str), f32>,
    /// What `widths` was measured for: the scale and the language.
    measured_for: Option<(u32, String)>,
}

/// What one frame of the ribbon produced.
#[derive(Clone, Debug, Default)]
pub struct RibbonOutput {
    /// The command id of a clicked, enabled item.
    pub clicked: Option<&'static str>,
    /// Where each [`Cell::Slot`] of the shown tab was laid out, for the app
    /// to draw its control in.
    pub slots: Vec<(&'static str, Rect)>,
    /// The slots of a collapsed panel's open flyout, and the layer it is
    /// drawn on, which their controls must be drawn on too.
    pub flyout_slots: Vec<(&'static str, Rect)>,
    pub flyout_layer: Option<egui::LayerId>,
}

/// What the ribbon needs to know about commands, supplied by the app so the
/// ribbon does not depend on the command registry.
pub trait CommandSource {
    /// Disabled items are drawn dimmed and ignore clicks. Unknown commands
    /// should report `false`.
    fn is_enabled(&self, command: &str) -> bool;
    /// Shortcut text for tooltips, e.g. `"Ctrl+Z"`.
    fn shortcut_text(&self, command: &str) -> Option<&str>;
    /// Toggled-on items (e.g. the armed drawing tool) are drawn pressed.
    fn is_active(&self, _command: &str) -> bool {
        false
    }
}

/// Bundle passed down while drawing.
struct Ctx<'a> {
    pub(super) theme: &'a Theme,
    pub(super) source: &'a dyn CommandSource,
    /// The width the tab leaves over, given to its [`Column::Stretch`].
    pub(super) spare: f32,
}

impl Ctx<'_> {
    pub(super) fn tooltip(&self, item: &Item) -> String {
        let label = tr(item.label);
        match self.source.shortcut_text(item.command) {
            Some(shortcut) => format!("{label} ({shortcut})"),
            None => label.into_owned(),
        }
    }
}

impl Ribbon {
    /// Draw the tab strip and the active tab's panels. Returns the command id
    /// of a clicked, enabled item and where the slots went.
    pub fn show(
        &self,
        ui: &mut Ui,
        theme: &Theme,
        state: &mut RibbonState,
        source: &dyn CommandSource,
    ) -> RibbonOutput {
        self.show_with(ui, theme, state, source, (&mut |_| {}, &mut |_| {}))
    }

    /// [`show`](Self::show), with `lead` drawn in the tab strip before the
    /// tabs (the app's menu button and quick access toolbar) and `trail` at
    /// its right end, so that they share its row.
    pub fn show_with(
        &self,
        ui: &mut Ui,
        theme: &Theme,
        state: &mut RibbonState,
        source: &dyn CommandSource,
        extra: (Extra, Extra),
    ) -> RibbonOutput {
        let c = &theme.colors;
        let mut cx = Ctx {
            theme,
            source,
            spare: 0.0,
        };
        let mut out = RibbonOutput::default();
        state.active_tab = state.active_tab.min(self.tabs.len().saturating_sub(1));
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

        let before = state.active_tab;
        tabs::show(ui, theme, &mut state.active_tab, &self.tabs, extra);
        if state.active_tab != before {
            state.open_panel = None;
            state.open_collapsed = None;
        }

        let Some(tab) = self.tabs.get(state.active_tab) else {
            return out;
        };
        let available = ui.available_width() - 12.0;
        let (collapsed, used) = self.collapsed_panels(ui, &cx, state, tab, available);
        cx.spare = (available - used).max(0.0);
        if !collapsed.iter().any(|c| *c) || state.open_collapsed.is_some_and(|(_, i)| !collapsed[i])
        {
            state.open_collapsed = None;
        }
        Frame::new()
            .fill(c.ribbon_bg)
            .inner_margin(Margin::symmetric(6, 4))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    for (index, panel) in tab.panels.iter().enumerate() {
                        let id = (state.active_tab, index);
                        let height = if collapsed[index] {
                            collapse::shown(ui, &cx, panel, id, state, &mut out)
                        } else {
                            let start = ui.next_widget_position().x;
                            let (hit, height) =
                                panel::panel_body(ui, &cx, panel, id, state, &mut out.slots);
                            let width = ui.next_widget_position().x - start + collapse::DIVIDER_W;
                            // Kept as the panel needs it, without the spare.
                            let grown = if stretches(panel) { cx.spare } else { 0.0 };
                            state.widths.insert((tab.title, panel.title), width - grown);
                            if hit.is_some() {
                                out.clicked = hit;
                            }
                            height
                        };
                        divider(ui, c.divider, height);
                    }
                });
            });
        // Dark edge under the ribbon, as in AutoCAD.
        let (edge, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(edge, 0.0, c.divider);
        out
    }
}

impl Ribbon {
    /// Which panels of `tab` are collapsed to fit `available`, and the width
    /// they then take.
    fn collapsed_panels(
        &self,
        ui: &mut Ui,
        cx: &Ctx,
        state: &mut RibbonState,
        tab: &Tab,
        available: f32,
    ) -> (Vec<bool>, f32) {
        let now = (
            ui.ctx().pixels_per_point().to_bits(),
            rust_i18n::locale().to_string(),
        );
        if state.measured_for.as_ref() != Some(&now) {
            state.widths.clear();
            state.measured_for = Some(now);
        }
        let mut full = Vec::new();
        for (index, panel) in tab.panels.iter().enumerate() {
            let key = (tab.title, panel.title);
            let width = match state.widths.get(&key) {
                Some(width) => *width,
                None => {
                    let width = measure(ui, cx, panel, (state.active_tab, index), state);
                    state.widths.insert(key, width);
                    width
                }
            };
            full.push(width);
        }
        let small: Vec<f32> = tab
            .panels
            .iter()
            .map(|p| collapse::button_width(ui, p) + collapse::DIVIDER_W)
            .collect();
        let titles: Vec<&str> = tab.panels.iter().map(|p| p.title).collect();
        let order = collapse::order(&titles, &tab.collapse_first);
        let collapsed = collapse::plan(&full, &small, &order, available);
        let used = (0..full.len())
            .map(|i| if collapsed[i] { small[i] } else { full[i] })
            .sum();
        (collapsed, used)
    }
}

/// Whether `panel` holds a [`Column::Stretch`].
fn stretches(panel: &Panel) -> bool {
    panel
        .columns
        .iter()
        .any(|c| matches!(c, Column::Stretch { .. }))
}

/// How wide `panel` is when whole, found by drawing it where it cannot be
/// seen.
fn measure(ui: &mut Ui, cx: &Ctx, panel: &Panel, id: (usize, usize), state: &RibbonState) -> f32 {
    let room = Rect::from_min_size(ui.cursor().min, vec2(4000.0, 400.0));
    let mut hidden = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("ribbon_measure", panel.title))
            .max_rect(room)
            .layout(egui::Layout::left_to_right(egui::Align::Min))
            .invisible(),
    );
    let mut scratch = RibbonState {
        split_picks: state.split_picks.clone(),
        ..RibbonState::default()
    };
    let cx = Ctx { spare: 0.0, ..*cx };
    panel::panel_body(&mut hidden, &cx, panel, id, &mut scratch, &mut Vec::new());
    hidden.min_rect().width() + collapse::DIVIDER_W
}

/// The line after a panel, as tall as the panel.
fn divider(ui: &mut Ui, color: egui::Color32, height: f32) {
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size(vec2(1.0, height), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, color);
    ui.add_space(4.0);
}
