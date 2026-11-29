//! The rule that two forms on one grid do not overlap. Different grids may.
//!
//! Two forms overlap where a brick of one and a brick of the other share
//! any space: their boxes meet with more than a face. A brick's box is
//! taken whole, sloped or not, so what a sloped brick leaves of its box is
//! not counted as free: the game is never given two bricks of one grid
//! in one place. A form's parts on grids of their own take up nothing on
//! its grid.
//!
//! The editor keeps the rule three ways. A form moved where it would
//! overlap another is not moved: dragged over others, it is passed over
//! them and the others stay where they are. A form that changes shape, or
//! turns, pushes the forms it would overlap out of its way ([`push_away`]).
//! A form set down where others are is raised clear of them
//! ([`raise_clear`]).
//!
//! Whether two forms overlap is found from the boxes of their bricks, kept
//! for the last few forms asked about, as [`Form::bounds`] keeps their
//! boxes: a form being dragged is asked about every frame. Only the bricks
//! within the space the two forms' boxes share are looked at, swept along
//! x so that each is tried only against those beside it.
//! https://en.wikipedia.org/wiki/Sweep_and_prune
//!
//! [`Form::bounds`]: crate::form::Form::bounds

use crate::document::{Document, Placed};
use crate::form::Form;
use std::cell::RefCell;
use std::rc::Rc;

/// A box of the lattice: its low corner and its high one.
type Span = ([i32; 3], [i32; 3]);

/// How many forms' brick boxes are kept.
const KEEP: usize = 8;

/// How many forms one change may push, one after another, before the rest
/// are left where they are: a pushed form can push another.
const MOST_PUSHED: usize = 64;

/// The ways a form is pushed: along x and y either way, and up. Never down,
/// which would put a form on the ground under it.
const WAYS: [([i32; 3], usize, bool); 5] = [
    ([1, 0, 0], 0, true),
    ([-1, 0, 0], 0, false),
    ([0, 1, 0], 1, true),
    ([0, -1, 0], 1, false),
    ([0, 0, 1], 2, true),
];

/// The boxes of a form's bricks about its own origin, as it is turned and
/// flipped.
fn taken(placed: &Placed) -> Rc<Vec<Span>> {
    type Key = (Form, u8, u8);
    thread_local! {
        static KEPT: RefCell<Vec<(Key, Rc<Vec<Span>>)>> = const { RefCell::new(Vec::new()) };
    }
    let key = (placed.form, placed.quarter, placed.flip);
    let known = KEPT.with_borrow(|kept| {
        kept.iter().find(|(kept, _)| *kept == key).map(|(_, spans)| spans.clone())
    });
    known.unwrap_or_else(|| {
        let spans: Rc<Vec<Span>> =
            Rc::new(placed.bricks().iter().map(|brick| (brick.min, brick.max())).collect());
        KEPT.with_borrow_mut(|kept| {
            kept.truncate(KEEP - 1);
            kept.insert(0, (key, spans.clone()));
        });
        spans
    })
}

/// Whether two boxes share space: they meet with more than a face.
fn meet(a: &Span, b: &Span) -> bool {
    (0..3).all(|k| a.0[k] < b.1[k] && b.0[k] < a.1[k])
}

/// The box round a form, where it stands on its grid.
fn standing(placed: &Placed) -> Span {
    let (low, high) = placed.bounds();
    (
        std::array::from_fn(|k| low[k] + placed.at[k]),
        std::array::from_fn(|k| high[k] + placed.at[k]),
    )
}

/// Whether two forms take up any of the same space, as if they were on
/// one grid.
pub fn overlap(a: &Placed, b: &Placed) -> bool {
    let (ends_a, ends_b) = (standing(a), standing(b));
    if !meet(&ends_a, &ends_b) {
        return false;
    }
    // The space both boxes share: only bricks reaching into it can meet.
    let shared: Span = (
        std::array::from_fn(|k| ends_a.0[k].max(ends_b.0[k])),
        std::array::from_fn(|k| ends_a.1[k].min(ends_b.1[k])),
    );
    let within = |placed: &Placed, side: bool| {
        let at = placed.at;
        let moved = move |span: &Span| -> Span {
            (std::array::from_fn(|k| span.0[k] + at[k]), std::array::from_fn(|k| span.1[k] + at[k]))
        };
        let spans = taken(placed);
        let near: Vec<(Span, bool)> =
            spans.iter().map(moved).filter(|span| meet(span, &shared)).map(|s| (s, side)).collect();
        near
    };
    let mut all = within(a, false);
    all.extend(within(b, true));
    all.sort_unstable_by_key(|(span, _)| span.0[0]);
    // Swept along x: the boxes of each form whose x reaches past where the
    // next box begins.
    let mut active: [Vec<Span>; 2] = Default::default();
    for (span, side) in all {
        for list in &mut active {
            list.retain(|other| other.1[0] > span.0[0]);
        }
        if active[!side as usize].iter().any(|other| meet(other, &span)) {
            return true;
        }
        active[side as usize].push(span);
    }
    false
}

/// The first form on the same grid as form `id`, other than those in
/// `apart`, that it overlaps.
pub fn clash(document: &Document, id: u32, apart: &[u32]) -> Option<u32> {
    let placed = document.get(id)?;
    let others = document
        .on_grid(placed.grid)
        .filter(|other| other.id != id && !apart.contains(&other.id) && overlap(placed, other));
    others.map(|other| other.id).next()
}

/// The forms on form `id`'s grid that overlap it pushed out of its way,
/// and any that those then overlap pushed out of theirs. Each goes the
/// shortest way that clears the form pushing it: along x or y either way,
/// or up. Form `id` itself does not move.
pub fn push_away(document: &mut Document, id: u32) {
    let mut pushers = vec![id];
    let mut pushed = 0;
    while let Some(pusher) = pushers.pop() {
        let Some(by) = document.get(pusher).copied() else { continue };
        let others: Vec<Placed> = document
            .on_grid(by.grid)
            .filter(|other| other.id != pusher && other.id != id && overlap(&by, other))
            .copied()
            .collect();
        for other in others {
            if pushed == MOST_PUSHED {
                return;
            }
            let at = clear_of(&by, &other);
            document.change(other.id, |placed| placed.at = at);
            pushed += 1;
            pushers.push(other.id);
        }
    }
}

/// Where `other` goes to be clear of `by`: of the ways it can be pushed,
/// the one that moves it least. Along each way it is moved a microbrick
/// at a time until its bricks are clear, which is at the latest where its
/// box is clear of `by`'s.
fn clear_of(by: &Placed, other: &Placed) -> [i32; 3] {
    let (ends_by, ends_other) = (standing(by), standing(other));
    let way = |&(step, axis, high): &([i32; 3], usize, bool)| {
        let far = match high {
            true => ends_by.1[axis] - ends_other.0[axis],
            false => ends_other.1[axis] - ends_by.0[axis],
        };
        let at = |d: i32| std::array::from_fn(|k| other.at[k] + step[k] * d);
        let clear = (1..far).find(|d| !overlap(by, &Placed { at: at(*d), ..*other }));
        let d = clear.unwrap_or(far.max(1));
        (d, at(d))
    };
    let ways = WAYS.iter().map(way);
    ways.min_by_key(|(d, _)| *d).map_or(other.at, |(_, at)| at)
}

/// Form `placed` raised until it overlaps no other form on its grid in
/// `document`: set down on top of whatever it met. It need not be in the
/// document yet, as a form carried in from the panel is not, so that where
/// it is shown is where it will land.
pub fn raised(document: &Document, mut placed: Placed) -> Placed {
    for _ in 0..MOST_PUSHED {
        let mut others = document.on_grid(placed.grid).filter(|other| other.id != placed.id);
        let Some(met) = others.find(|other| overlap(&placed, other)) else { break };
        let top = standing(met).1[2];
        placed.at[2] += (top - standing(&placed).0[2]).max(1);
    }
    placed
}

/// Form `id` raised until it overlaps no other form on its grid (see
/// [`raised`]).
pub fn raise_clear(document: &mut Document, id: u32) {
    let Some(placed) = document.get(id).copied() else { return };
    let at = raised(document, placed).at;
    document.change(id, |placed| placed.at = at);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Document;
    use crate::form::Form;

    /// A cube of `size` added to grid 0 at `at`.
    fn cube(document: &mut Document, size: i64, at: [i32; 3]) -> u32 {
        let mut form = Form::new("cube").unwrap();
        (0..3).for_each(|axis| form.set(axis, size));
        document.add(form, 0, at, crate::form::UNPAINTED).unwrap()
    }

    /// A form not yet in the document, set where another stands, is
    /// raised onto it; one clear of the others stays where it is.
    #[test]
    fn a_form_to_be_added_is_raised_onto_what_it_would_meet() {
        let mut document = Document::of(Form::new("cube").unwrap());
        let below = cube(&mut document, 10, [40, 0, 0]);
        let mut new = *document.get(below).unwrap();
        new.id = u32::MAX;
        let raised = raised(&document, new);
        assert_eq!(raised.at, [40, 0, 10], "on top of the cube it met");
        assert!(document.on_grid(0).all(|other| !overlap(&raised, other)));
        let clear = Placed { at: [80, 0, 0], ..new };
        assert_eq!(super::raised(&document, clear).at, [80, 0, 0]);
    }

    #[test]
    fn forms_overlap_where_their_bricks_share_space() {
        let mut document = Document::of(Form::new("cube").unwrap());
        let a = document.forms()[0].id;
        document.change(a, |placed| (0..3).for_each(|k| placed.form.set(k, 10)));
        let b = cube(&mut document, 10, [10, 0, 0]);
        let get = |document: &Document, id| *document.get(id).unwrap();
        assert!(!overlap(&get(&document, a), &get(&document, b)), "side by side, faces touching");
        document.change(b, |placed| placed.at = [9, 0, 0]);
        assert!(overlap(&get(&document, a), &get(&document, b)), "one microbrick in");
        assert_eq!(clash(&document, a, &[]), Some(b));
        assert_eq!(clash(&document, a, &[b]), None, "unless it is set apart");
    }

    /// A ring's opening is free: a cube within it overlaps nothing, though
    /// it is within the ring's box.
    #[test]
    fn a_form_within_anothers_opening_is_clear_of_it() {
        let mut ring = Form::new("circle").unwrap();
        ring.set(0, 20);
        let mut document = Document::of(ring);
        let a = document.forms()[0].id;
        let b = cube(&mut document, 6, [0, 0, 0]);
        let get = |id| *document.get(id).unwrap();
        assert!(!overlap(&get(a), &get(b)));
    }

    /// A form grown into another pushes it the shortest way clear, and
    /// one pushed into a third pushes that too; the form that grew stays.
    #[test]
    fn a_grown_form_pushes_the_others_clear() {
        let mut document = Document::of(Form::new("cube").unwrap());
        let a = document.forms()[0].id;
        document.change(a, |placed| (0..3).for_each(|k| placed.form.set(k, 10)));
        let b = cube(&mut document, 4, [12, 0, 0]);
        let c = cube(&mut document, 4, [16, 0, 0]);
        let was = *document.get(a).unwrap();
        // The first grows 6 along x each way: 16 wide, to x 8 from its middle.
        document.change(a, |placed| placed.form.set(0, 22));
        push_away(&mut document, a);
        let get = |id| *document.get(id).unwrap();
        assert_eq!(get(a).at, was.at, "the form that grew stays");
        for (x, y) in [(a, b), (a, c), (b, c)] {
            assert!(!overlap(&get(x), &get(y)), "{x} and {y}");
        }
        assert!(get(b).at[0] > 12 && get(c).at[0] > 16, "along x, the shortest way");
        assert_eq!((get(b).at[2], get(c).at[2]), (0, 0), "and not down or up");
    }

    #[test]
    fn a_form_set_down_on_another_is_raised_clear() {
        let mut document = Document::of(Form::new("cube").unwrap());
        let a = document.forms()[0].id;
        let b = cube(&mut document, 5, [0, 0, 2]);
        raise_clear(&mut document, b);
        let get = |id| *document.get(id).unwrap();
        assert!(!overlap(&get(a), &get(b)));
        assert_eq!(standing(&get(b)).0[2], standing(&get(a)).1[2], "on its top");
    }
}
