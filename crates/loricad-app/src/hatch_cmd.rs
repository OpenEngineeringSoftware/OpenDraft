//! HATCH: fill areas with a pattern, a solid colour or a user-defined set of
//! lines. The geometry is `loricad_core::hatch`; this only asks.
//!
//! As AutoCAD's HATCH, the areas are chosen one after the other, by points
//! picked inside them (the boundary is traced from the curves that are
//! visible, with the objects inside as islands: `loricad_core::hatch::trace`)
//! or by the objects around them (Select objects; Pick internal point goes
//! back), mixed as wished. Each one is added to a preview of the hatch, Undo
//! takes the last one back, and Enter makes one hatch of them all
//! (`hatch_areas.rs`). A point picked in an island fills it. Objects already
//! selected when the command starts are the first area. Pattern, Scale,
//! Angle, Spacing, Double, Style and Origin change the preview and are
//! remembered as `HPNAME`, `HPSCALE`, `HPANG`, `HPSPACE`, `HPDOUBLE`,
//! `HPISLANDDETECTION` (see `hatch_memory.rs`). A hatch is put behind its
//! boundary in the drawing order, as AutoCAD's default `HPDRAWORDER` does.
//! Several separate hatches at once (AutoCAD's `HPSEPARATE`) are not built.

use loricad_commands::{Answer, Cancelled, Editor, NumberOptions, Options, PointOptions};
use loricad_core::hatch::{builtin, HatchError, HatchLimits, HatchStyle};
use loricad_core::{Entity, EntityId, HatchEntity, Point};
use loricad_ui::key;

use crate::defaults::EditorDefaults;
use crate::hatch_areas::{from_objects, from_point, swept_objects, Areas};
use crate::hatch_memory::{FillChoice, Memory};
use crate::message_language::because;
use loricad_commands::Wording;

/// The option that chooses areas by their objects.
pub(crate) const SELECT: &str = key!("Select objects");
/// The option, and the first prompt, that chooses areas by points.
pub(crate) const PICK: &str = key!("Pick internal point");
pub(crate) const PICK_MORE: &str =
    key!("Pick another internal point or press Enter to accept the hatch");
pub(crate) const SELECTING: &str = key!("Select objects to hatch");
pub(crate) const SELECTING_MORE: &str =
    key!("Select more objects or press Enter to accept the hatch");
/// Asked while the settings cannot draw the hatch.
pub(crate) const CHANGE: &str = key!("Change the settings");
const UNDO: &str = key!("Undo");
// The options' own prompts, which the Hatch Creation tab answers too.
pub(crate) const PATTERN: &str = key!("Enter a pattern name, SOLID, USER, or ? to list");
pub(crate) const SCALE: &str = key!("Specify a scale for the pattern");
pub(crate) const ANGLE: &str = key!("Specify an angle for the pattern");
pub(crate) const SPACING: &str = key!("Specify the spacing between lines");

/// What the current settings are, as a line for the command line.
pub(crate) fn summary(m: &Memory) -> Wording {
    let yes = |on: bool| Wording::plain(if on { key!("Yes") } else { key!("No") });
    let angle = m.angle.to_degrees().to_string();
    let said = match &m.fill {
        FillChoice::Solid => Wording::new(
            key!("Current hatch: SOLID   Island style=%{style}   Associative=%{associative}"),
            &[],
        ),
        FillChoice::UserDefined => Wording::new(
            key!("Current hatch: User defined   Spacing=%{spacing}   Angle=%{angle}   Double=%{double}   Island style=%{style}   Associative=%{associative}"),
            &[("spacing", &m.spacing.to_string()), ("angle", &angle)],
        )
        .part("double", yes(m.double)),
        FillChoice::Named(name) => Wording::new(
            key!("Current hatch: %{name}   Scale=%{scale}   Angle=%{angle}   Island style=%{style}   Associative=%{associative}"),
            &[("name", name), ("scale", &m.scale.to_string()), ("angle", &angle)],
        ),
    };
    said.part("style", Wording::plain(m.style.label()))
        .part("associative", yes(m.associative))
}

/// The options that apply to the current fill.
pub(crate) fn with_keywords<T>(
    options: Options<T>,
    fill: &FillChoice,
    creating: bool,
) -> Options<T> {
    let options = options.keyword("Pattern", "P");
    let options = match fill {
        FillChoice::Solid => options,
        FillChoice::UserDefined => options
            .keyword("Angle", "A")
            .keyword("Spacing", "SP")
            .keyword("Double", "D"),
        FillChoice::Named(_) => options.keyword("Scale", "S").keyword("Angle", "A"),
    };
    let options = options.keyword("Style", "T");
    let options = if creating {
        options.keyword("Associativity", "AS")
    } else {
        options
    };
    match fill {
        FillChoice::Solid => options,
        _ => options.keyword("Origin", "O"),
    }
}

fn ask_pattern(ed: &Editor) -> Result<(), Cancelled> {
    loop {
        let typed = ed.get_string(
            Options::<String>::new(PATTERN).default(ed.defaults().hatch.get().name()),
        )?;
        let text = typed.trim();
        if text == "?" {
            let names: Vec<&str> = builtin().names().collect();
            ed.say(Wording::new(
                key!("Patterns: SOLID, USER, %{names}"),
                &[("names", &names.join(", "))],
            ));
            continue;
        }
        let name = if text.eq_ignore_ascii_case("u") {
            "_USER"
        } else {
            text
        };
        match Memory::choice_named(name) {
            Some(choice) => {
                ed.defaults().hatch.change(|m| m.fill = choice);
                return Ok(());
            }
            None => ed.say(Wording::new(
                key!("Pattern \"%{name}\" not found. Enter ? to list."),
                &[("name", text)],
            )),
        }
    }
}

fn positive(ed: &Editor, message: &str, current: f64) -> Result<f64, Cancelled> {
    loop {
        let value = ed.get_number(NumberOptions::new(message).default(current))?;
        if value.is_finite() && value > 0.0 {
            return Ok(value);
        }
        ed.say(key!("Requires a positive number."));
    }
}

fn ask_style(ed: &Editor) -> Result<(), Cancelled> {
    let answer = ed.get_keyword(
        Options::<String>::new(key!("Enter island detection style"))
            .keyword("Normal", "N")
            .keyword("Outer", "O")
            .keyword("Ignore", "I")
            .default(ed.defaults().hatch.get().style.label().to_owned()),
    )?;
    let style = match answer.as_str() {
        "Outer" => HatchStyle::Outer,
        "Ignore" => HatchStyle::Ignore,
        _ => HatchStyle::Normal,
    };
    ed.defaults().hatch.change(|m| m.style = style);
    Ok(())
}

/// Carries out one of the option keywords.
pub(crate) fn adjust(ed: &Editor, keyword: &str) -> Result<(), Cancelled> {
    match keyword {
        "Pattern" => ask_pattern(ed)?,
        "Scale" => {
            let scale = positive(ed, SCALE, ed.defaults().hatch.get().scale)?;
            ed.defaults().hatch.change(|m| m.scale = scale);
        }
        "Angle" => {
            // Counted from the coordinate system's X axis, as AutoCAD's HPANG.
            let angle = ed.get_angle(
                NumberOptions::new(ANGLE)
                    .default(ed.defaults().hatch.get().angle)
                    .turn(),
            )?;
            ed.defaults().hatch.change(|m| m.angle = angle);
        }
        "Spacing" => {
            let spacing = positive(ed, SPACING, ed.defaults().hatch.get().spacing)?;
            ed.defaults().hatch.change(|m| m.spacing = spacing);
        }
        "Double" => {
            let answer = ed.get_keyword(
                Options::<String>::new(key!("Double hatch area"))
                    .keyword("Yes", "Y")
                    .keyword("No", "N")
                    .default(
                        if ed.defaults().hatch.get().double {
                            "Yes"
                        } else {
                            "No"
                        }
                        .to_owned(),
                    ),
            )?;
            ed.defaults().hatch.change(|m| m.double = answer == "Yes");
        }
        "Style" => ask_style(ed)?,
        "Associativity" => {
            let answer = ed.get_keyword(
                Options::<String>::new(key!("Associate the hatch with its boundary"))
                    .keyword("Yes", "Y")
                    .keyword("No", "N")
                    .default(
                        if ed.defaults().hatch.get().associative {
                            "Yes"
                        } else {
                            "No"
                        }
                        .to_owned(),
                    ),
            )?;
            ed.defaults()
                .hatch
                .change(|m| m.associative = answer == "Yes");
        }
        "Origin" => {
            let origin = ed.get_point(PointOptions::new(key!("Specify an origin point")))?;
            // Kept in the coordinate system, as AutoCAD's HPORIGIN.
            let origin = ed.read(move |doc| doc.ccs().from_world(origin))?;
            ed.defaults().hatch.change(|m| m.origin = origin);
        }
        _ => {}
    }
    Ok(())
}

/// How far a curve of the boundary may stray when the preview is checked.
pub(crate) fn check_tolerance(h: &loricad_core::HatchEntity) -> f64 {
    h.bounds().map_or(1e-6, |b| {
        ((b.max.x - b.min.x).hypot(b.max.y - b.min.y) * 1e-4).max(1e-9)
    })
}

/// How the areas are being chosen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// By points picked inside them.
    Points,
    /// By the objects around them.
    Objects,
}

/// One answer, whichever way the areas are being chosen.
enum Got {
    Point(Point),
    Objects(Vec<EntityId>),
    Keyword(String),
    Enter,
}

/// The hatch `areas` make with the current settings: `Ok(None)` if they make
/// none (no area yet), `Err(why)` if the settings cannot make one.
fn hatch_of(ed: &Editor, areas: &Areas) -> Result<Result<Option<HatchEntity>, String>, Cancelled> {
    let loops = areas.loops();
    if loops.is_empty() {
        return Ok(Ok(None));
    }
    let ccs = ed.read(|doc| doc.ccs())?;
    let memory = ed.defaults().hatch.get();
    let mut hatch = match memory.hatch(loops, ccs) {
        Ok(h) => h,
        Err(why) => return Ok(Err(why.to_string())),
    };
    hatch.seed_points = areas.seeds();
    hatch.associative = memory.associative;
    if !hatch.associative {
        hatch = hatch.detached();
    }
    Ok(Ok(Some(hatch)))
}

/// Add the area bounded by `ids`, leaving out the objects already chosen.
fn add_objects(ed: &Editor, areas: &mut Areas, ids: Vec<EntityId>) -> Result<(), Cancelled> {
    let (known, new): (Vec<EntityId>, Vec<EntityId>) =
        ids.into_iter().partition(|id| areas.has_selected(*id));
    if !known.is_empty() {
        ed.say(Wording::count(
            known.len(),
            key!("%{count} object is already part of the hatch."),
            key!("%{count} objects are already part of the hatch."),
        ));
    }
    if !new.is_empty() {
        if let Some(area) = from_objects(ed, new)? {
            areas.push(area);
        }
    }
    Ok(())
}

/// Ask for the next area, in `mode`, showing `hatch` (the areas so far).
fn ask(
    ed: &Editor,
    mode: Mode,
    hatch: Option<&HatchEntity>,
    problem: bool,
    undo: bool,
) -> Result<Got, Cancelled> {
    let fill = ed.defaults().hatch.get().fill;
    match mode {
        Mode::Points => {
            let message = match (hatch, problem) {
                (_, true) => CHANGE,
                (None, false) => PICK,
                (Some(_), false) => PICK_MORE,
            };
            let mut options = PointOptions::new(message);
            if let Some(shown) = hatch.cloned() {
                options = options.ghost(move |_| vec![Entity::Hatch(Box::new(shown.clone()))]);
            }
            let options = options.keyword(SELECT, "SE");
            let options = if undo {
                options.keyword(UNDO, "U")
            } else {
                options
            };
            Ok(match ed.ask_point(with_keywords(options, &fill, true))? {
                Answer::Value(at) => Got::Point(at),
                Answer::Keyword(k) => Got::Keyword(k),
                Answer::Enter => Got::Enter,
            })
        }
        Mode::Objects => {
            let message = if hatch.is_some() {
                SELECTING_MORE
            } else {
                SELECTING
            };
            // Each object clicked (or window drawn) is taken at once, as
            // in AutoCAD: an option chosen next loses nothing.
            let mut options = Options::new(message).allow_empty();
            if let Some(shown) = hatch.cloned() {
                options = options.ghost(move |_| vec![Entity::Hatch(Box::new(shown.clone()))]);
            }
            let options = options.keyword(PICK, "K");
            let options = if undo {
                options.keyword(UNDO, "U")
            } else {
                options
            };
            Ok(
                match ed.ask_object_or_sweep(with_keywords(options, &fill, true))? {
                    Answer::Value(swept) => Got::Objects(swept_objects(ed, swept)?),
                    Answer::Keyword(k) => Got::Keyword(k),
                    Answer::Enter => Got::Enter,
                },
            )
        }
    }
}

/// HATCH. See the module notes.
pub fn hatch_objects(ed: &mut Editor) -> Result<(), Cancelled> {
    let mut areas = Areas::default();
    let mut mode = Mode::Points;
    let chosen = ed.pickset().to_vec();
    if !chosen.is_empty() {
        add_objects(ed, &mut areas, chosen)?;
    }
    ed.say(summary(&ed.defaults().hatch.get()));
    loop {
        let hatch = match hatch_of(ed, &areas)? {
            Ok(h) => h,
            Err(why) => {
                ed.say(because(key!("Unable to hatch: %{why}"), why));
                adjust(ed, "Pattern")?;
                continue;
            }
        };
        let problem: Option<HatchError> = hatch.as_ref().and_then(|h| {
            h.evaluate(check_tolerance(h), &HatchLimits::default())
                .err()
        });
        if let Some(why) = &problem {
            ed.say(because(key!("The hatch cannot be drawn: %{why}."), why));
        }
        let got = ask(
            ed,
            mode,
            hatch.as_ref(),
            problem.is_some(),
            !areas.is_empty(),
        )?;
        match got {
            Got::Point(at) => {
                if hatch
                    .as_ref()
                    .is_some_and(|h| h.contains(at, check_tolerance(h)))
                {
                    ed.say(key!("That area is already part of the hatch."));
                } else if let Some(area) = from_point(ed, at)? {
                    areas.push(area);
                }
            }
            Got::Objects(ids) => add_objects(ed, &mut areas, ids)?,
            Got::Keyword(k) if k == SELECT => mode = Mode::Objects,
            Got::Keyword(k) if k == PICK => mode = Mode::Points,
            Got::Keyword(k) if k == UNDO => {
                areas.undo();
            }
            Got::Keyword(k) => {
                adjust(ed, &k)?;
                ed.say(summary(&ed.defaults().hatch.get()));
            }
            Got::Enter => {
                let Some(hatch) = hatch else { return Ok(()) };
                if problem.is_some() {
                    ed.say(key!("Change the scale or spacing first."));
                    continue;
                }
                let sources = areas.sources();
                ed.transaction("Hatch", move |tx| {
                    // Behind the first of its boundary objects.
                    let first = sources
                        .iter()
                        .filter_map(|id| tx.document().position(*id).map(|p| (p, *id)))
                        .min()
                        .map(|(_, id)| id);
                    let entity = Entity::Hatch(Box::new(hatch));
                    match first {
                        Some(id) => tx.add_behind(entity, id),
                        None => tx.add(entity),
                    }
                    Ok(())
                })?;
                ed.say(key!("Hatch made."));
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use loricad_core::hatch::HatchFill;

    use super::*;
    use crate::state::AppState;

    fn rectangle(min: f64, max: f64) -> Entity {
        Entity::Rectangle {
            min: Point::new(min, min),
            max: Point::new(max, max),
        }
    }

    fn entities(state: &AppState) -> Vec<Entity> {
        let objects = state.session().document().objects();
        objects.iter().map(|o| o.entity.clone()).collect()
    }

    fn started(items: &[Entity]) -> AppState {
        started_with(items, |_| {})
    }

    /// As `started`, with the remembered settings changed first.
    fn started_with(items: &[Entity], remembered: impl FnOnce(&mut Memory)) -> AppState {
        let mut state = AppState::new();
        state.defaults().hatch.change(remembered);
        for e in items {
            state.add_entity(e.clone());
        }
        state.select_all();
        state.start_command("Hatch", hatch_objects);
        state.settle_command();
        state
    }

    fn the_hatch(state: &AppState) -> loricad_core::HatchEntity {
        entities(state)
            .into_iter()
            .find_map(|e| match e {
                Entity::Hatch(h) => Some(*h),
                _ => None,
            })
            .expect("a hatch")
    }

    #[test]
    fn selected_objects_are_hatched_behind_them_in_one_undo_step() {
        let mut state = started(&[rectangle(0.0, 10.0), rectangle(3.0, 7.0)]);
        assert!(state.is_running("Hatch"), "the preview waits for Enter");
        state.answer_enter();
        state.settle_command();
        assert!(!state.is_running("Hatch"));
        let now = entities(&state);
        assert_eq!(now.len(), 3);
        // Drawn behind the first boundary object.
        assert!(matches!(now[0], Entity::Hatch(_)), "{now:?}");
        let h = the_hatch(&state);
        assert_eq!(h.loops.len(), 2);
        assert!(matches!(h.fill, HatchFill::Pattern(_)));
        // Normal style: the island is a hole.
        assert!((h.area(1e-3).unwrap() - (100.0 - 16.0)).abs() < 1e-9);
        state.undo();
        assert_eq!(entities(&state).len(), 2);
        state.redo();
        assert!(matches!(entities(&state)[0], Entity::Hatch(_)));
    }

    #[test]
    fn the_options_change_the_hatch_and_are_remembered() {
        let mut state = started(&[rectangle(0.0, 10.0), rectangle(3.0, 7.0)]);
        state.answer_keyword("Style");
        state.settle_command();
        state.answer_keyword("Ignore");
        state.settle_command();
        state.answer_keyword("Scale");
        state.settle_command();
        assert!(state.answer_typed("4"));
        state.settle_command();
        state.answer_enter();
        state.settle_command();
        let h = the_hatch(&state);
        assert_eq!(h.style, HatchStyle::Ignore);
        assert!((h.area(1e-3).unwrap() - 100.0).abs() < 1e-9);
        let HatchFill::Pattern(p) = &h.fill else {
            panic!("pattern");
        };
        assert_eq!(p.scale_or_spacing, 4.0);
        assert_eq!(state.defaults().hatch.get().scale, 4.0);
        assert_eq!(state.defaults().hatch.get().style, HatchStyle::Ignore);
    }

    #[test]
    fn solid_and_user_defined_fills_come_from_the_pattern_option() {
        let mut state = started(&[rectangle(0.0, 10.0)]);
        state.answer_keyword("Pattern");
        state.settle_command();
        assert!(state.answer_typed("solid"));
        state.settle_command();
        state.answer_enter();
        state.settle_command();
        assert_eq!(the_hatch(&state).fill, HatchFill::Solid);
        // And lines of a spacing, at an angle.
        let mut state = started(&[rectangle(0.0, 10.0)]);
        state.answer_keyword("Pattern");
        state.settle_command();
        assert!(state.answer_typed("u"));
        state.settle_command();
        state.answer_keyword("Spacing");
        state.settle_command();
        assert!(state.answer_typed("2"));
        state.settle_command();
        state.answer_enter();
        state.settle_command();
        let HatchFill::Pattern(p) = the_hatch(&state).fill else {
            panic!("pattern");
        };
        assert_eq!(p.scale_or_spacing, 2.0);
        assert_eq!(p.name, "_USER");
        let _ = PI;
    }

    #[test]
    fn objects_that_do_not_close_are_refused_and_nothing_is_added() {
        let line = Entity::Line {
            start: Point::new(0.0, 0.0),
            end: Point::new(5.0, 0.0),
        };
        let mut state = started(std::slice::from_ref(&line));
        // Back at the first prompt, with the problem said.
        assert!(state
            .cmdline
            .log
            .iter()
            .any(|l| l.contains("Unable to hatch")));
        assert_eq!(entities(&state), [line]);
        state.cancel();
        assert_eq!(entities(&state).len(), 1);
    }

    #[test]
    fn a_pattern_too_dense_to_draw_cannot_be_accepted() {
        let mut state = started_with(&[rectangle(0.0, 1000.0)], |m| m.scale = 1e-7);
        assert!(state
            .cmdline
            .log
            .iter()
            .any(|l| l.contains("The hatch cannot be drawn")));
        state.answer_enter();
        state.settle_command();
        assert!(state.is_running("Hatch"), "still waiting");
        assert_eq!(entities(&state).len(), 1);
        state.cancel();
    }

    fn picking(items: &[Entity]) -> AppState {
        let mut state = AppState::new();
        for e in items {
            state.add_entity(e.clone());
        }
        state.start_command("Hatch", hatch_objects);
        state.settle_command();
        state
    }

    #[test]
    fn an_internal_point_finds_the_boundary_and_the_islands_inside_it() {
        let circle = Entity::Circle {
            center: Point::new(10.0, 10.0),
            radius: 3.0,
        };
        let mut state = picking(&[rectangle(0.0, 20.0), circle]);
        assert!(state.is_running("Hatch"), "waiting for a point");
        state.answer_point(Point::new(1.0, 10.0));
        state.settle_command();
        state.answer_enter();
        state.settle_command();
        let h = the_hatch(&state);
        assert_eq!(h.loops.len(), 2, "the square and the circle as an island");
        assert_eq!(h.seed_points, [Point::new(1.0, 10.0)]);
        assert!((h.area(1e-3).unwrap() - (400.0 - 9.0 * PI)).abs() < 0.1);
        // Drawn behind the objects that bound it.
        assert!(matches!(entities(&state)[0], Entity::Hatch(_)));
        state.undo();
        assert_eq!(entities(&state).len(), 2);
    }

    #[test]
    fn a_point_that_nothing_surrounds_says_so_and_asks_again() {
        let mut state = picking(&[rectangle(0.0, 10.0)]);
        state.answer_point(Point::new(50.0, 50.0));
        state.settle_command();
        assert!(state
            .cmdline
            .log
            .iter()
            .any(|l| l.contains("valid hatch boundary not found")));
        assert!(state.is_running("Hatch"));
        assert_eq!(entities(&state).len(), 1);
        state.answer_point(Point::new(5.0, 5.0));
        state.settle_command();
        state.answer_enter();
        state.settle_command();
        assert_eq!(entities(&state).len(), 2);
    }

    #[test]
    fn a_new_hatch_follows_its_boundary_when_that_is_moved_and_undo_puts_both_back() {
        let mut state = started(&[rectangle(0.0, 10.0), rectangle(3.0, 7.0)]);
        state.answer_enter();
        state.settle_command();
        let h = the_hatch(&state);
        assert!(h.associative);
        assert!(h.loops.iter().all(|l| l.sources.len() == 1));
        let boundary = state.session().document().objects()[1].id; // the outer square
        let moved = rectangle(0.0, 10.0).translated(40.0, 0.0);
        state.perform(loricad_commands::ModifyEntities::new(
            "Move",
            vec![(boundary, moved)],
        ));
        let after = the_hatch(&state);
        assert!(after.associative);
        // The outer loop followed; the island stayed where it was.
        assert!(after.bounds().unwrap().max.x > 49.0);
        state.undo();
        assert_eq!(the_hatch(&state).bounds().unwrap().max.x, 10.0);
        assert!(the_hatch(&state).associative);
    }

    #[test]
    fn with_associativity_off_the_hatch_is_independent() {
        let mut state = started_with(&[rectangle(0.0, 10.0)], |m| m.associative = false);
        state.answer_enter();
        state.settle_command();
        let h = the_hatch(&state);
        assert!(!h.associative && h.loops[0].sources.is_empty());
    }

    #[test]
    fn a_picked_point_hatch_follows_a_boundary_made_of_lines() {
        let line = |a: (f64, f64), b: (f64, f64)| Entity::Line {
            start: Point::new(a.0, a.1),
            end: Point::new(b.0, b.1),
        };
        let walls = [
            line((0.0, 0.0), (10.0, 0.0)),
            line((10.0, 0.0), (10.0, 10.0)),
            line((10.0, 10.0), (0.0, 10.0)),
            line((0.0, 10.0), (0.0, 0.0)),
        ];
        let mut state = picking(&walls);
        state.answer_point(Point::new(5.0, 5.0));
        state.settle_command();
        state.answer_enter();
        state.settle_command();
        assert!(the_hatch(&state).associative);
        // Stretch the right wall and the top corner outward: still closed.
        let ids: Vec<_> = state
            .session()
            .document()
            .objects()
            .iter()
            .filter(|o| matches!(o.entity, Entity::Line { .. }))
            .map(|o| o.id)
            .collect();
        state.perform(loricad_commands::ModifyEntities::new(
            "Stretch",
            vec![
                (ids[1], line((14.0, 0.0), (14.0, 10.0))),
                (ids[0], line((0.0, 0.0), (14.0, 0.0))),
                (ids[2], line((14.0, 10.0), (0.0, 10.0))),
            ],
        ));
        let h = the_hatch(&state);
        assert!(h.associative, "still follows");
        assert!((h.area(1e-3).unwrap() - 140.0).abs() < 1e-6);
    }
}

#[cfg(test)]
#[path = "hatch_cmd_areas_tests.rs"]
mod areas_tests;
