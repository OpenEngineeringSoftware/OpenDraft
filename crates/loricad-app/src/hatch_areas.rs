//! The areas HATCH has been given so far: each point picked inside an area
//! and each set of objects selected adds one, and Undo takes the last one
//! back. Together they make one hatch, as AutoCAD's HATCH does by default.

use loricad_canvas::{select_in, Region};
use loricad_commands::{Cancelled, Editor, Picked, Swept, Wording};
use loricad_core::hatch::{loops_and_sources, trace, BoundarySource, HatchLoop};
use loricad_core::{Entity, EntityId, Point};
use loricad_ui::key;

use crate::edges_sweep::ask_window;
use crate::match_props::window_or_crossing;
use crate::message_language::because;

/// Ends closer than this count as meeting, as for JOIN.
const GAP: f64 = 1e-6;

/// One area: what one point or one selection found.
#[derive(Clone, Debug)]
pub(crate) struct Area {
    pub loops: Vec<HatchLoop>,
    /// The objects the outer boundary is made of, for the drawing order.
    pub sources: Vec<EntityId>,
    /// The objects selected for it (none for a point picked).
    pub selected: Vec<EntityId>,
    /// The point it was found from.
    pub seed: Option<Point>,
}

#[derive(Debug, Default)]
pub(crate) struct Areas(Vec<Area>);

impl Areas {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn push(&mut self, area: Area) {
        self.0.push(area);
    }

    /// Take back the last area, if any.
    pub fn undo(&mut self) -> Option<Area> {
        self.0.pop()
    }

    /// The loops of every area, see [`merged`].
    pub fn loops(&self) -> Vec<HatchLoop> {
        merged(self.0.iter().flat_map(|a| a.loops.iter().cloned()))
    }

    /// The objects the outer boundaries are made of, each once.
    pub fn sources(&self) -> Vec<EntityId> {
        let mut all: Vec<EntityId> = Vec::new();
        for id in self.0.iter().flat_map(|a| a.sources.iter()) {
            if !all.contains(id) {
                all.push(*id);
            }
        }
        all
    }

    pub fn seeds(&self) -> Vec<Point> {
        self.0.iter().filter_map(|a| a.seed).collect()
    }

    /// Whether `id` was selected for one of the areas.
    pub fn has_selected(&self, id: EntityId) -> bool {
        self.0.iter().any(|a| a.selected.contains(&id))
    }
}

/// Whether `a` and `b` are the same boundary found twice: made of the same
/// objects, in the same place (an island's loop and the outer loop of the
/// island picked inside differ in direction and flags).
fn same(a: &HatchLoop, b: &HatchLoop) -> bool {
    let ids = |l: &HatchLoop| {
        let mut ids: Vec<EntityId> = l
            .sources
            .iter()
            .filter_map(|s| match s {
                BoundarySource::Entity(id) => Some(*id),
                BoundarySource::External { .. } => None,
            })
            .collect();
        ids.sort();
        ids.dedup();
        ids
    };
    if ids(a) != ids(b) {
        return false;
    }
    match (a.bounds(), b.bounds()) {
        (Some(p), Some(q)) => {
            let size = (p.max.x - p.min.x).hypot(p.max.y - p.min.y);
            let near = |u: Point, v: Point| (u.x - v.x).hypot(u.y - v.y) <= size * 1e-6 + 1e-9;
            near(p.min, q.min) && near(p.max, q.max)
        }
        _ => a.boundary == b.boundary,
    }
}

/// `loops` with a loop given twice taken out both times: an island picked as
/// an area of its own is then filled, not a hole in a hole.
pub(crate) fn merged(loops: impl IntoIterator<Item = HatchLoop>) -> Vec<HatchLoop> {
    let mut kept: Vec<HatchLoop> = Vec::new();
    for l in loops {
        match kept.iter().position(|k| same(k, &l)) {
            Some(at) => {
                kept.remove(at);
            }
            None => kept.push(l),
        }
    }
    kept
}

/// The objects an object prompt was answered with: the one clicked, or
/// those in the window started by a click in empty space, or along a path.
pub(crate) fn swept_objects(ed: &Editor, swept: Swept) -> Result<Vec<EntityId>, Cancelled> {
    let region = match swept {
        Swept::Object(Picked { id, .. }) => return Ok(vec![id]),
        Swept::Missed { at, .. } => {
            let corners = ask_window(ed, at)?;
            let twist = ed.read(|doc| doc.view_twist())?;
            window_or_crossing(corners, twist)
        }
        Swept::Path { points, .. } => Region::Fence(points),
    };
    ed.read(move |doc| select_in(doc, &region))
}

fn source(id: EntityId) -> BoundarySource {
    BoundarySource::Entity(id)
}

/// The area bounded by `ids`, or `None` after saying why there is none.
pub(crate) fn from_objects(ed: &Editor, ids: Vec<EntityId>) -> Result<Option<Area>, Cancelled> {
    let wanted = ids.clone();
    let objects = ed.read(move |doc| -> Vec<(EntityId, Entity)> {
        wanted
            .iter()
            .filter_map(|id| doc.object(*id).map(|o| (*id, o.entity.clone())))
            .collect()
    })?;
    let found: Vec<Entity> = objects.iter().map(|(_, e)| e.clone()).collect();
    match loops_and_sources(&found, GAP) {
        Ok((pairs, ignored)) => {
            let loops = pairs
                .into_iter()
                .map(|(l, used)| {
                    l.with_sources(used.iter().map(|&i| source(objects[i].0)).collect())
                })
                .collect();
            if ignored > 0 {
                ed.say(Wording::count(
                    ignored,
                    key!("%{count} object cannot be hatched and was left out."),
                    key!("%{count} objects cannot be hatched and were left out."),
                ));
            }
            Ok(Some(Area {
                loops,
                sources: ids.clone(),
                selected: ids,
                seed: None,
            }))
        }
        Err(why) => {
            ed.say(because(key!("Unable to hatch: %{why}."), why));
            Ok(None)
        }
    }
}

/// The area around `at` bounded by what is visible in the space being
/// edited, or `None` after saying why there is none.
pub(crate) fn from_point(ed: &Editor, at: Point) -> Result<Option<Area>, Cancelled> {
    let drawn = ed.read(|doc| -> Vec<(EntityId, Entity)> {
        doc.visible_objects()
            .map(|o| (o.id, o.entity.clone()))
            .collect()
    })?;
    let entities: Vec<Entity> = drawn.iter().map(|(_, e)| e.clone()).collect();
    let extent = entities
        .iter()
        .map(Entity::bounds)
        .filter(loricad_core::Bounds::is_finite)
        .reduce(|a, b| a.union(b))
        .map_or(1.0, |b| (b.max.x - b.min.x).hypot(b.max.y - b.min.y));
    // Curves are followed to a hundred-thousandth of the drawing's size.
    match trace(&entities, at, (extent * 1e-5).max(1e-9)) {
        Ok(t) => Ok(Some(Area {
            sources: t.outer_sources.iter().map(|&i| drawn[i].0).collect(),
            loops: t
                .loops
                .into_iter()
                .zip(&t.loop_sources)
                .map(|(l, used)| l.with_sources(used.iter().map(|&i| source(drawn[i].0)).collect()))
                .collect(),
            selected: Vec::new(),
            seed: Some(at),
        })),
        Err(why) => {
            ed.say(because("%{why}.", why));
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(min: f64, max: f64, id: u64) -> HatchLoop {
        let e = Entity::Rectangle {
            min: Point::new(min, min),
            max: Point::new(max, max),
        };
        let (mut loops, _) = loops_and_sources(&[e], 1e-9).unwrap();
        loops.remove(0).0.with_sources(vec![source(EntityId(id))])
    }

    #[test]
    fn a_loop_given_twice_cancels_out() {
        let (outer, island) = (square(0.0, 10.0, 1), square(3.0, 7.0, 2));
        let kept = merged([outer.clone(), island.clone(), island.clone()]);
        assert_eq!(kept, std::slice::from_ref(&outer));
        assert_eq!(merged([outer.clone(), island.clone()]).len(), 2);
        // Made of other objects: another boundary, even in the same place.
        assert_eq!(merged([island.clone(), square(3.0, 7.0, 3)]).len(), 2);
    }

    #[test]
    fn undo_takes_the_last_area_back() {
        let mut areas = Areas::default();
        assert!(areas.undo().is_none());
        for (min, id) in [(0.0, 1), (20.0, 2)] {
            areas.push(Area {
                loops: vec![square(min, min + 5.0, id)],
                sources: vec![EntityId(id)],
                selected: vec![EntityId(id)],
                seed: None,
            });
        }
        assert_eq!(areas.loops().len(), 2);
        assert!(areas.has_selected(EntityId(2)));
        assert!(areas.undo().is_some());
        assert_eq!(areas.loops().len(), 1);
        assert_eq!(areas.sources(), [EntityId(1)]);
        assert!(!areas.has_selected(EntityId(2)));
    }
}
