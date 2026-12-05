//! The Hatch Creation tab: the contextual ribbon tab shown while HATCH runs
//! (`ribbon_def/hatch.rs`, drawn by `hatch_tab_ui.rs`), as AutoCAD 2020's.
//!
//! The tab drives the command, never the drawing: each change is the short
//! list of answers the prompts would be given (an option, then its value),
//! sent one at a time as the command asks for them. A list stops, unsent, as
//! soon as the command asks something else (the user typed in the meantime).
//! Numbers go as numbers, so an angle does not depend on the drawing's angle
//! units. The settings the tab shows are HATCH's remembered ones
//! (`hatch_memory.rs`), which the command updates as it is answered.

use std::collections::VecDeque;

use loricad_commands::{Prompt as Ask, Reply};
use loricad_core::hatch::HatchStyle;

use crate::hatch_cmd::{
    ANGLE, CHANGE, PATTERN, PICK, PICK_MORE, SCALE, SELECT, SELECTING, SELECTING_MORE, SPACING,
};
use crate::hatch_memory::FillChoice;
use crate::state::AppState;

/// The name HATCH runs under.
pub(crate) const HATCH: &str = "Hatch";

/// A change made in the tab.
#[derive(Clone, Debug, PartialEq)]
pub enum HatchTabEdit {
    /// Add areas by points picked inside them.
    PickPoints,
    /// Add areas by the objects around them.
    SelectObjects,
    /// A pattern name, `SOLID` or `USER`.
    Pattern(String),
    Scale(f64),
    /// Radians, from the coordinate system's X axis.
    Angle(f64),
    Spacing(f64),
    Double(bool),
    Style(HatchStyle),
    Associative(bool),
    /// Ask for the pattern's origin on the drawing.
    Origin,
    /// Make the hatch of the areas chosen (or end the command if there is
    /// none yet), as Enter.
    Close,
}

/// One answer to give the command.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// One of the waiting prompt's options.
    Keyword(&'static str),
    /// A value, for the prompt with this message.
    Value(&'static str, Reply),
    Enter,
}

impl Step {
    /// Whether `ask` is the prompt this answer is for.
    fn fits(&self, ask: &Ask) -> bool {
        match self {
            Step::Keyword(k) => ask.keywords.iter().any(|w| w.label == *k),
            Step::Value(message, _) => ask.message == *message,
            Step::Enter => true,
        }
    }
}

/// The answers waiting to be given, and the change made in the tab while
/// they were (only the last one is kept: a turn of the wheel gives many).
#[derive(Debug, Default)]
pub struct HatchSteps(VecDeque<Step>, Option<HatchTabEdit>);

/// Where HATCH is: at one of its own prompts, or elsewhere (an option's
/// value, a window being drawn, between prompts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Waiting for a point inside an area.
    Picking,
    /// Waiting for an object around an area.
    Selecting,
    /// Anywhere else.
    Other,
}

fn stage_of(ask: Option<&Ask>) -> Stage {
    match ask {
        Some(a) if [PICK, PICK_MORE, CHANGE].contains(&a.message.as_str()) => Stage::Picking,
        Some(a) if [SELECTING, SELECTING_MORE].contains(&a.message.as_str()) => Stage::Selecting,
        _ => Stage::Other,
    }
}

fn yes_no(on: bool) -> &'static str {
    if on {
        "Yes"
    } else {
        "No"
    }
}

/// The answers that make `edit` at `stage`.
fn steps(edit: HatchTabEdit, stage: Stage) -> Vec<Step> {
    use HatchTabEdit as E;
    use Step::{Keyword, Value};
    match (edit, stage) {
        (E::Close, _) => vec![Step::Enter],
        (E::PickPoints, Stage::Selecting) => vec![Keyword(PICK)],
        (E::SelectObjects, Stage::Picking) => vec![Keyword(SELECT)],
        (E::PickPoints | E::SelectObjects, _) => vec![],
        (E::Pattern(name), _) => vec![Keyword("Pattern"), Value(PATTERN, Reply::Text(name))],
        (E::Scale(v), _) => vec![Keyword("Scale"), Value(SCALE, Reply::Number(v))],
        (E::Angle(v), _) => vec![Keyword("Angle"), Value(ANGLE, Reply::Number(v))],
        (E::Spacing(v), _) => vec![Keyword("Spacing"), Value(SPACING, Reply::Number(v))],
        (E::Double(on), _) => vec![Keyword("Double"), Keyword(yes_no(on))],
        (E::Associative(on), _) => vec![Keyword("Associativity"), Keyword(yes_no(on))],
        (E::Style(style), _) => vec![Keyword("Style"), Keyword(style.label())],
        (E::Origin, _) => vec![Keyword("Origin")],
    }
}

impl AppState {
    /// Whether the Hatch Creation tab is wanted: HATCH is running.
    pub fn hatching(&self) -> bool {
        self.is_running(HATCH)
    }

    /// Where HATCH is, for the tab.
    pub fn hatch_stage(&self) -> Stage {
        if !self.hatching() || self.hatch_tab_busy() {
            return Stage::Other;
        }
        stage_of(self.waiting())
    }

    /// Whether answers from the tab are still being given.
    fn hatch_tab_busy(&self) -> bool {
        !self.cmdline.hatch_steps.0.is_empty()
    }

    /// Whether the tab's settings can be changed now: HATCH waits at one of
    /// its own prompts, or is still taking the tab's last change.
    pub fn hatch_tab_ready(&self) -> bool {
        self.hatching()
            && (self.hatch_tab_busy()
                || matches!(self.hatch_stage(), Stage::Picking | Stage::Selecting))
    }

    /// Whether the fill chosen has an origin (a solid fill has none).
    pub fn hatch_origin_applies(&self) -> bool {
        self.defaults().hatch.get().fill != FillChoice::Solid
    }

    /// Make `edit`, by answering HATCH's prompts.
    pub fn hatch_tab(&mut self, edit: HatchTabEdit) {
        if self.hatching() && self.hatch_tab_busy() {
            // Made once the answers before it are given.
            self.cmdline.hatch_steps.1 = Some(edit);
            return;
        }
        let stage = self.hatch_stage();
        if stage == Stage::Other {
            return;
        }
        self.cmdline.hatch_steps.0.extend(steps(edit, stage));
        self.feed_steps();
    }

    /// Give the waiting answers while HATCH asks for them, then the change
    /// made meanwhile; called each frame.
    pub(crate) fn feed_hatch_steps(&mut self) {
        self.feed_steps();
        if !self.hatch_tab_busy() {
            if let Some(edit) = self.cmdline.hatch_steps.1.take() {
                self.hatch_tab(edit);
            }
        }
    }

    fn feed_steps(&mut self) {
        while let Some(step) = self.cmdline.hatch_steps.0.front().cloned() {
            if !self.hatching() {
                self.cmdline.hatch_steps = HatchSteps::default();
                return;
            }
            // Busy between prompts: the rest waits for the next frame.
            let Some(ask) = self.waiting() else { return };
            if !step.fits(ask) {
                self.cmdline.hatch_steps = HatchSteps::default();
                return;
            }
            self.cmdline.hatch_steps.0.pop_front();
            match step {
                Step::Keyword(k) => self.answer_keyword(k),
                Step::Value(_, reply) => self.reply(reply),
                Step::Enter => self.answer_enter(),
            }
        }
    }
}

#[cfg(test)]
#[path = "hatch_tab_tests.rs"]
mod tests;
