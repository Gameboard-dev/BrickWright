//! The rule that two forms on one grid do not overlap. Different grids may.
//!
//! Two forms overlap where a brick of one and a brick of the other share
//! any space, as the game judges it: more than a face, an edge or a
//! corner. A sloped brick takes up only its solid, not its whole box
//! ([`crate::brick::hull`]), so a ramp turned over fits flush against another
//! ramp, though their boxes overlap, as it can in the game. A form's
//! parts on grids of their own take up nothing on its grid.
//!
//! The editor keeps the rule four ways. A form dragged along the ground
//! over others climbs onto them: it is raised by the least that clears
//! them ([`lift`]), and comes down again past them. Moved any other way, a
//! form that would overlap another is not moved. A form that changes
//! shape, or turns, pushes the forms it would overlap out of its way
//! ([`push_away`]). A form set down where others are is raised clear of
//! them ([`raise_clear`]).
//!
//! The bricks of each form are kept for the last few forms asked about, as
//! [`Form::bounds`] keeps their boxes: a form being dragged is asked about
//! every frame. Only the bricks within the space the two forms' boxes
//! share are looked at, swept along x so that each is tried only against
//! those beside it.
//! <https://en.wikipedia.org/wiki/Sweep_and_prune>
//!
//! [`Form::bounds`]: crate::form::Form::bounds

use crate::brick::hull;
use crate::brick::shape::CUBE;
use crate::brick::Brick;
use crate::document::{Document, Placed};
use crate::form::Form;
use std::cell::RefCell;
use std::rc::Rc;

/// A box of the lattice: its low corner and its high one.
type Span = ([i32; 3], [i32; 3]);

/// How many forms' bricks are kept.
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

/// A form's bricks about its own origin, as it is turned and flipped.
fn taken(placed: &Placed) -> Rc<Vec<Brick>> {
    type Key = (Form, u8, u8);
    thread_local! {
        static KEPT: RefCell<Vec<(Key, Rc<Vec<Brick>>)>> = const { RefCell::new(Vec::new()) };
    }
    let key = (placed.form, placed.quarter, placed.flip);
    let known = KEPT.with_borrow(|kept| kept.iter().find(|(kept, _)| *kept == key).map(|(_, bricks)| bricks.clone()));
    known.unwrap_or_else(|| {
        let bricks = Rc::new(placed.bricks());
        KEPT.with_borrow_mut(|kept| {
            kept.truncate(KEEP - 1);
            kept.insert(0, (key, bricks.clone()));
        });
        bricks
    })
}

/// Whether two boxes share space along their first `axes` axes: they
/// meet with more than a face.
fn meet(a: &Span, b: &Span, axes: usize) -> bool {
    (0..axes).all(|k| a.0[k] < b.1[k] && b.0[k] < a.1[k])
}

/// The box round a form, where it stands on its grid.
fn standing(placed: &Placed) -> Span {
    let (low, high) = placed.bounds();
    (std::array::from_fn(|k| low[k] + placed.at[k]), std::array::from_fn(|k| high[k] + placed.at[k]))
}

/// The space two boxes share along their first `axes` axes, and all of
/// space along the rest.
fn shared(a: &Span, b: &Span, axes: usize) -> Span {
    let low = std::array::from_fn(|k| if k < axes { a.0[k].max(b.0[k]) } else { i32::MIN });
    let high = std::array::from_fn(|k| if k < axes { a.1[k].min(b.1[k]) } else { i32::MAX });
    (low, high)
}

/// A form's bricks where it stands on its grid, those whose boxes reach
/// into `region` along its first `axes` axes, added to `into` as of
/// `side`.
fn near(placed: &Placed, region: &Span, axes: usize, side: bool, into: &mut Vec<(Brick, bool)>) {
    let at = placed.at;
    let bricks = taken(placed);
    let standing = bricks.iter().map(|brick| Brick { min: std::array::from_fn(|k| brick.min[k] + at[k]), ..*brick });
    into.extend(standing.filter(|brick| meet(&(brick.min, brick.max()), region, axes)).map(|brick| (brick, side)));
}

/// Each brick of the first side, `false`, with each of the second whose
/// box it meets along the first `axes` axes, swept along x, until `each`
/// says to stop. Returns whether it stopped.
fn sweep(mut all: Vec<(Brick, bool)>, axes: usize, mut each: impl FnMut(&Brick, &Brick) -> bool) -> bool {
    all.sort_unstable_by_key(|(brick, _)| brick.min[0]);
    // The bricks of each side whose x reaches past where the next brick
    // begins.
    let mut active: [Vec<Brick>; 2] = Default::default();
    for (brick, side) in all {
        for list in &mut active {
            list.retain(|other| other.max()[0] > brick.min[0]);
        }
        let span = (brick.min, brick.max());
        for other in active[!side as usize].iter().filter(|other| meet(&(other.min, other.max()), &span, axes)) {
            let stop = if side { each(other, &brick) } else { each(&brick, other) };
            if stop {
                return true;
            }
        }
        active[side as usize].push(brick);
    }
    false
}

/// The bricks of two forms that reach into the space their boxes share
/// along the first `axes` axes, `a`'s on the first side.
fn facing(a: &Placed, b: &Placed, axes: usize) -> Vec<(Brick, bool)> {
    let region = shared(&standing(a), &standing(b), axes);
    let mut all = Vec::new();
    near(a, &region, axes, false, &mut all);
    near(b, &region, axes, true, &mut all);
    all
}

/// Whether two forms take up any of the same space, as if they were on
/// one grid.
pub fn overlap(a: &Placed, b: &Placed) -> bool {
    meet(&standing(a), &standing(b), 3) && sweep(facing(a, b, 3), 3, hull::share_space)
}

/// How far the forms `moving`, standing where they are to go, must be
/// raised together to share no space with the other forms on their grids:
/// the least whole cells, and nought where they are clear. Raised so
/// far, they stand on what they met, its slopes included.
///
/// Only bricks over or under one another can meet as a form is raised:
/// each pair whose boxes overlap seen from above. A pair's boxes meet at
/// a range of heights, which is exactly where two whole boxes meet, and
/// holds the heights where two bricks' solids meet when either is sloped
/// ([`hull::heights_met`]). So the height is found from nought upwards:
/// of the pairs whose boxes meet at it, a pair of whole boxes, or a
/// sloped pair whose solids meet there, sends it past that pair's
/// range, and the first height that none sends further is the answer. A
/// drag asks this each frame, and the solids of a sloped pair are worked
/// out only once the height has reached its boxes, which is seldom more
/// than the pairs about where the form comes to rest.
pub fn lift(document: &Document, moving: &[Placed]) -> i32 {
    // Each pair's boxes' heights and its bricks. A pair whose boxes meet
    // only below nought can't hold the forms up, and is not kept.
    struct Pair {
        boxes: (i64, i64),
        bricks: (Brick, Brick),
    }
    let mut pairs: Vec<Pair> = Vec::new();
    for placed in moving {
        let ends = standing(placed);
        let still = |other: &&Placed| moving.iter().all(|m| m.id != other.id) && meet(&ends, &standing(other), 2);
        for other in document.on_grid(placed.grid).filter(still) {
            sweep(facing(placed, other, 2), 2, |brick, other| {
                let boxes =
                    (other.min[2] as i64 - brick.max()[2] as i64 + 1, other.max()[2] as i64 - brick.min[2] as i64 - 1);
                if boxes.1 >= 0 {
                    pairs.push(Pair { boxes, bricks: (*brick, *other) });
                }
                false
            });
        }
    }
    pairs.sort_unstable_by_key(|pair| pair.boxes.0);
    // The pairs whose boxes meet at the height reached, by their place in
    // `pairs`, and the first pair not yet looked at.
    let (mut open, mut next) = (Vec::new(), 0);
    // The heights where a sloped pair's solids meet, by its place in
    // `pairs`, once worked out: a few pairs, so a list.
    let mut solids: Vec<(usize, Vec<(i64, i64)>)> = Vec::new();
    let mut height = 0;
    loop {
        while next < pairs.len() && pairs[next].boxes.0 <= height {
            open.push(next);
            next += 1;
        }
        open.retain(|&n| pairs[n].boxes.1 >= height);
        // Whole boxes first: they cost nothing to work out.
        let whole = |pair: &Pair| pair.bricks.0.shape == CUBE && pair.bricks.1.shape == CUBE;
        let past_whole = open.iter().filter(|&&n| whole(&pairs[n])).map(|&n| pairs[n].boxes.1 + 1).max();
        if let Some(past) = past_whole {
            height = past;
            continue;
        }
        let mut past = None;
        for &n in &open {
            let known = solids.iter().position(|(m, _)| *m == n).unwrap_or_else(|| {
                let mut met = Vec::new();
                hull::heights_met(&pairs[n].bricks.0, &pairs[n].bricks.1, &mut met);
                solids.push((n, met));
                solids.len() - 1
            });
            if let Some(&(_, high)) = solids[known].1.iter().find(|(low, high)| *low <= height && height <= *high) {
                past = Some(high + 1);
                break;
            }
        }
        match past {
            Some(past) => height = past,
            None => break,
        }
    }
    i32::try_from(height).unwrap_or(i32::MAX)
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
/// the one that moves it least, and of those the first in [`WAYS`]. Along
/// each way it is moved a cell at a time until its bricks are clear, which
/// is at the latest where its box is clear of `by`'s. The ways are tried
/// together, a cell further each round, so that the search ends at the
/// least distance: tried one way after another, each way would be
/// followed to its own end, and along a long side that is many times
/// further than the way that wins.
fn clear_of(by: &Placed, other: &Placed) -> [i32; 3] {
    let (ends_by, ends_other) = (standing(by), standing(other));
    // How far along each way its box is clear of `by`'s, at least a cell.
    let far = WAYS.map(|(_, axis, high)| {
        let far = match high {
            true => ends_by.1[axis] - ends_other.0[axis],
            false => ends_other.1[axis] - ends_by.0[axis],
        };
        far.max(1)
    });
    let at = |step: [i32; 3], d: i32| std::array::from_fn(|k| other.at[k] + step[k] * d);
    // The first way along which `other` is clear `d` cells along.
    let clear = |d: i32| {
        for (&(step, ..), far) in WAYS.iter().zip(far) {
            if d == far || (d < far && !overlap(by, &Placed { at: at(step, d), ..*other })) {
                return Some(at(step, d));
            }
        }
        None
    };
    let least = far.into_iter().min().expect("there are ways");
    (1..=least).find_map(clear).expect("the way of the least `far` is clear there at the latest")
}

/// Form `placed` raised until it overlaps no other form on its grid in
/// `document`: set down on whatever it met ([`lift`]). It need not be in
/// the document yet, as a form carried in from the panel is not, so that
/// where it is shown is where it will land.
pub fn raised(document: &Document, mut placed: Placed) -> Placed {
    placed.at[2] = placed.at[2].saturating_add(lift(document, &[placed]));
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

    /// A cube of `size` microbricks added to grid 0 at `at`, in cells.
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
        let below = cube(&mut document, 10, [80, 0, 0]);
        let mut new = *document.get(below).unwrap();
        new.id = u32::MAX;
        let raised = raised(&document, new);
        assert_eq!(raised.at, [80, 0, 20], "on top of the cube it met");
        assert!(document.on_grid(0).all(|other| !overlap(&raised, other)));
        let clear = Placed { at: [160, 0, 0], ..new };
        assert_eq!(super::raised(&document, clear).at, [160, 0, 0]);
    }

    #[test]
    fn forms_overlap_where_their_bricks_share_space() {
        let mut document = Document::of(Form::new("cube").unwrap());
        let a = document.forms()[0].id;
        document.change(a, |placed| (0..3).for_each(|k| placed.form.set(k, 10)));
        let b = cube(&mut document, 10, [20, 0, 0]);
        let get = |document: &Document, id| *document.get(id).unwrap();
        assert!(!overlap(&get(&document, a), &get(&document, b)), "side by side, faces touching");
        document.change(b, |placed| placed.at = [18, 0, 0]);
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
        let b = cube(&mut document, 4, [24, 0, 0]);
        let c = cube(&mut document, 4, [32, 0, 0]);
        let was = *document.get(a).unwrap();
        // The first grows 6 along x each way: 16 wide, to x 8 from its middle.
        document.change(a, |placed| placed.form.set(0, 22));
        push_away(&mut document, a);
        let get = |id| *document.get(id).unwrap();
        assert_eq!(get(a).at, was.at, "the form that grew stays");
        for (x, y) in [(a, b), (a, c), (b, c)] {
            assert!(!overlap(&get(x), &get(y)), "{x} and {y}");
        }
        assert!(get(b).at[0] > 24 && get(c).at[0] > 32, "along x, the shortest way");
        assert_eq!((get(b).at[2], get(c).at[2]), (0, 0), "and not down or up");
    }

    /// Whether any brick of one form and any of the other have boxes that
    /// meet: the rule as it was before sloped bricks were judged by their
    /// solids.
    fn boxes_meet(a: &Placed, b: &Placed) -> bool {
        let standing = |placed: &Placed| -> Vec<Span> {
            let at = placed.at;
            placed
                .bricks()
                .iter()
                .map(|b| (std::array::from_fn(|k| b.min[k] + at[k]), std::array::from_fn(|k| b.max()[k] + at[k])))
                .collect()
        };
        let (ours, theirs) = (standing(a), standing(b));
        ours.iter().any(|x| theirs.iter().any(|y| meet(x, y, 3)))
    }

    /// A circle's rim has ramps where it runs aslant. Two circles slid
    /// together along the diagonal meet ramp to ramp: the nearest they
    /// come clear is nearer than their bricks' boxes would allow, the
    /// ramps flush, and one microbrick nearer they overlap.
    #[test]
    fn ramps_fit_flush_where_their_boxes_meet() {
        let mut document = Document::of(Form::new("circle").unwrap());
        let a = document.forms()[0];
        let form = a.form;
        let b = document.add(form, 0, [200, 200, 0], crate::form::UNPAINTED).unwrap();
        let b = *document.get(b).unwrap();
        let at = |d: i32| Placed { at: [d, d, 0], ..b };
        let nearest = (0..100).rev().take_while(|&d| !overlap(&a, &at(d))).last().unwrap();
        assert!(boxes_meet(&a, &at(nearest)), "the ramps share boxes at {nearest}");
        assert!(overlap(&a, &at(nearest - 1)));
    }

    /// A form carried over two stacked on each other is raised onto the
    /// top one; over the ground beside them it is not raised at all.
    #[test]
    fn a_form_is_lifted_onto_a_stack() {
        let mut document = Document::of(Form::new("cube").unwrap());
        let below = document.forms()[0].id;
        document.change(below, |placed| (0..3).for_each(|k| placed.form.set(k, 10)));
        cube(&mut document, 6, [4, 4, 20]);
        let carried = cube(&mut document, 4, [80, 0, 0]);
        let mut carried = *document.get(carried).unwrap();
        assert_eq!(lift(&document, &[carried]), 0, "clear where it is");
        carried.at = [6, 6, 0];
        assert_eq!(lift(&document, &[carried]), 32, "on the top one, 16 microbricks up");
        // A cube stands with its middle at its x and y: this one reaches
        // from -6 to -2, over the lower cube (-5 to 5) and not the top one
        // (-1 to 5).
        carried.at = [-8, -8, 0];
        assert_eq!(lift(&document, &[carried]), 20, "only over the lower one, 10 microbricks up");
        let lifted = Placed { at: [-8, -8, 20], ..carried };
        assert!(document.on_grid(0).filter(|o| o.id != carried.id).all(|o| !overlap(&lifted, o)));
    }

    /// Over a form standing half a microbrick up or over, a carried form
    /// is lifted by halves: just clear of it, and one half lower it would
    /// overlap. Lifted by whole microbricks it would float half a
    /// microbrick over it.
    #[test]
    fn a_form_is_lifted_flush_onto_one_half_a_microbrick_up() {
        for below in [[1, 0, 1], [0, 1, 1], [1, 1, 0], [-3, 5, 3]] {
            let mut document = Document::of(Form::new("cube").unwrap());
            let first = document.forms()[0].id;
            document.change(first, |placed| placed.at = [0, 0, 0]);
            let lower = cube(&mut document, 10, [0; 3]);
            document.change(lower, |placed| placed.at = below);
            document.change(first, |placed| placed.at = [180, 0, 0]);
            for over in [[0, 0, 0], [1, 0, 0], [0, -1, 1], [3, 3, 0]] {
                let carried = cube(&mut document, 4, [0; 3]);
                let carried = Placed { at: over, ..*document.get(carried).unwrap() };
                document.remove(carried.id);
                let up = lift(&document, &[carried]);
                let at = |up: i32| Placed { at: [carried.at[0], carried.at[1], carried.at[2] + up], ..carried };
                let others = || document.on_grid(0);
                assert!(others().all(|o| !overlap(&at(up), o)), "clear at {up}, below {below:?}, over {over:?}");
                assert!(others().any(|o| overlap(&at(up - 1), o)), "flush at {up}, below {below:?}, over {over:?}");
                assert_eq!(standing(&at(up)).0[2], standing(document.get(lower).unwrap()).1[2]);
            }
        }
    }

    /// A form pushed clear by one that grew stops flush against it, to
    /// the half microbrick, when the two stand an odd number of halves
    /// apart: pushed a whole microbrick at a time it would stop half a
    /// microbrick short or past.
    #[test]
    fn a_form_is_pushed_flush_to_the_half() {
        for at in [[25, 0, 1], [21, 1, 0], [19, -1, 3]] {
            let mut document = Document::of(Form::new("cube").unwrap());
            let a = document.forms()[0].id;
            document.change(a, |placed| (0..3).for_each(|k| placed.form.set(k, 10)));
            let b = cube(&mut document, 4, [0; 3]);
            document.change(b, |placed| placed.at = at);
            document.change(a, |placed| placed.form.set(0, 22));
            push_away(&mut document, a);
            let get = |id| *document.get(id).unwrap();
            assert!(!overlap(&get(a), &get(b)), "pushed from {at:?}");
            assert_eq!(standing(&get(b)).0[0], standing(&get(a)).1[0], "flush along x, from {at:?}");
            assert_eq!(&get(b).at[1..], &at[1..], "and not across or up, from {at:?}");
        }
    }
}
