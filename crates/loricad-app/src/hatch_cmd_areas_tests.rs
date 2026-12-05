//! HATCH with several areas: points, objects, both, and Undo.

use std::f64::consts::PI;

use loricad_core::{Entity, EntityId, HatchEntity, Point};

use super::{hatch_objects, PICK, SELECT, UNDO};
use crate::state::AppState;

fn square(x: f64, side: f64) -> Entity {
    Entity::Rectangle {
        min: Point::new(x, 0.0),
        max: Point::new(x + side, side),
    }
}

/// Three 10-unit squares side by side, 20 apart, nothing selected.
fn three_squares() -> (AppState, Vec<EntityId>) {
    let mut state = AppState::new();
    for x in [0.0, 20.0, 40.0] {
        state.add_entity(square(x, 10.0));
    }
    let ids = ids(&state);
    state.start_command("Hatch", hatch_objects);
    state.settle_command();
    (state, ids)
}

fn ids(state: &AppState) -> Vec<EntityId> {
    let objects = state.session().document().objects();
    objects.iter().map(|o| o.id).collect()
}

fn hatches(state: &AppState) -> Vec<HatchEntity> {
    let objects = state.session().document().objects();
    objects
        .iter()
        .filter_map(|o| match &o.entity {
            Entity::Hatch(h) => Some((**h).clone()),
            _ => None,
        })
        .collect()
}

fn click(state: &mut AppState, x: f64, y: f64) {
    state.answer_point(Point::new(x, y));
    state.settle_command();
}

fn keyword(state: &mut AppState, label: &str) {
    state.answer_keyword(label);
    state.settle_command();
}

/// Click each of `ids` (on its left side) at the object prompt.
fn select(state: &mut AppState, ids: &[EntityId]) {
    for id in ids {
        let at = state
            .session()
            .document()
            .object(*id)
            .unwrap()
            .entity
            .bounds()
            .min;
        state.answer_object(at, Some(*id), false);
        state.settle_command();
    }
}

fn enter(state: &mut AppState) {
    state.answer_enter();
    state.settle_command();
}

fn said(state: &AppState, text: &str) -> bool {
    state.cmdline.log.iter().any(|l| l.contains(text))
}

/// The one hatch made, after checking there is only one.
fn one_hatch(state: &AppState) -> HatchEntity {
    let made = hatches(state);
    assert_eq!(made.len(), 1, "one hatch for all the areas");
    made[0].clone()
}

#[test]
fn points_picked_in_two_areas_make_one_hatch_and_a_click_does_not_accept_it() {
    let (mut state, _) = three_squares();
    click(&mut state, 5.0, 5.0);
    assert!(
        state.is_running("Hatch"),
        "a click adds an area, Enter accepts"
    );
    click(&mut state, 25.0, 5.0);
    assert!(hatches(&state).is_empty());
    enter(&mut state);
    assert!(!state.is_running("Hatch"));
    let h = one_hatch(&state);
    assert_eq!(h.loops.len(), 2);
    assert_eq!(h.seed_points.len(), 2);
    assert!((h.area(1e-3).unwrap() - 200.0).abs() < 1e-9);
    // One undo step.
    state.undo();
    assert!(hatches(&state).is_empty());
}

#[test]
fn a_point_in_an_area_already_chosen_is_left_out() {
    let (mut state, _) = three_squares();
    click(&mut state, 5.0, 5.0);
    click(&mut state, 6.0, 6.0);
    assert!(said(&state, "already part of the hatch"));
    enter(&mut state);
    assert_eq!(one_hatch(&state).loops.len(), 1);
}

#[test]
fn a_point_picked_in_an_island_fills_it() {
    let mut state = AppState::new();
    state.add_entity(square(0.0, 20.0));
    state.add_entity(Entity::Circle {
        center: Point::new(10.0, 10.0),
        radius: 3.0,
    });
    state.start_command("Hatch", hatch_objects);
    state.settle_command();
    click(&mut state, 1.0, 10.0);
    click(&mut state, 10.0, 10.0);
    enter(&mut state);
    let h = one_hatch(&state);
    assert_eq!(h.loops.len(), 1, "the island's loop cancels out");
    assert!((h.area(1e-3).unwrap() - 400.0).abs() < 1e-6);
    let _ = PI;
}

#[test]
fn undo_takes_the_last_area_back() {
    let (mut state, _) = three_squares();
    click(&mut state, 5.0, 5.0);
    click(&mut state, 25.0, 5.0);
    keyword(&mut state, UNDO);
    enter(&mut state);
    let h = one_hatch(&state);
    assert_eq!(h.loops.len(), 1);
    assert!(h.contains(Point::new(5.0, 5.0), 1e-6));
}

#[test]
fn objects_selected_in_turn_make_one_hatch() {
    let (mut state, ids) = three_squares();
    keyword(&mut state, SELECT);
    select(&mut state, &ids[..1]);
    assert!(state.is_running("Hatch"), "more objects can be selected");
    select(&mut state, &ids[2..]);
    enter(&mut state);
    assert!(!state.is_running("Hatch"));
    assert_eq!(one_hatch(&state).loops.len(), 2);
}

#[test]
fn an_object_selected_twice_counts_once() {
    let (mut state, ids) = three_squares();
    keyword(&mut state, SELECT);
    select(&mut state, &ids[..1]);
    select(&mut state, &ids[..2]);
    assert!(said(&state, "1 object is already part of the hatch"));
    enter(&mut state);
    assert_eq!(one_hatch(&state).loops.len(), 2);
}

#[test]
fn points_and_objects_can_be_mixed() {
    let (mut state, ids) = three_squares();
    click(&mut state, 5.0, 5.0);
    keyword(&mut state, SELECT);
    select(&mut state, &ids[1..2]);
    keyword(&mut state, PICK);
    click(&mut state, 45.0, 5.0);
    enter(&mut state);
    let h = one_hatch(&state);
    assert_eq!(h.loops.len(), 3);
    assert!((h.area(1e-3).unwrap() - 300.0).abs() < 1e-9);
}

#[test]
fn objects_selected_before_the_command_are_the_first_area() {
    let mut state = AppState::new();
    for x in [0.0, 20.0] {
        state.add_entity(square(x, 10.0));
    }
    state.select_ids(ids(&state)[..1].to_vec(), false);
    state.start_command("Hatch", hatch_objects);
    state.settle_command();
    click(&mut state, 25.0, 5.0);
    enter(&mut state);
    assert_eq!(one_hatch(&state).loops.len(), 2);
}

#[test]
fn an_object_clicked_is_kept_when_an_option_follows_without_enter() {
    let (mut state, ids) = three_squares();
    keyword(&mut state, SELECT);
    select(&mut state, &ids[..1]);
    // Straight to the points, no Enter in between.
    keyword(&mut state, PICK);
    click(&mut state, 25.0, 5.0);
    enter(&mut state);
    assert_eq!(one_hatch(&state).loops.len(), 2);
}
