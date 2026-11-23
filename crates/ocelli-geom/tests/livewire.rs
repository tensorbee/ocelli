//! Hand-computed fixtures for the local rules in `.claude/plans/F-077-design.md`.
//!
//! The 2 by 2 costs are 1, 100, 1, 1. The route through the cost-100 pixel
//! sums to 101. The route through `(0, 1)` sums to 2. The mask marks only
//! the pixels that route visits.

use ocelli_core::{Pt, World};
use ocelli_geom::{GeomError, livewire_mask, livewire_path};

fn world(x: f64, y: f64, z: f64) -> Pt<World> {
    Pt::new(x, y, z)
}

fn path(costs: &[f64], start: Pt<World>, goal: Pt<World>) -> Vec<Pt<World>> {
    let result = livewire_path(costs, 2, 2, start, goal);
    assert!(result.is_ok());
    let Ok(path) = result else {
        unreachable!("asserted immediately above")
    };
    path
}

#[test]
fn the_cheap_path_follows_the_gradient() {
    let found = path(
        &[1.0, 100.0, 1.0, 1.0],
        world(0.0, 0.0, 9.0),
        world(1.0, 1.0, 4.0),
    );
    assert_eq!(
        found,
        vec![
            world(0.0, 0.0, 0.0),
            world(0.0, 1.0, 0.0),
            world(1.0, 1.0, 0.0)
        ]
    );
}

#[test]
fn the_mask_is_the_visited_pixels() {
    let found = path(
        &[1.0, 100.0, 1.0, 1.0],
        world(0.0, 0.0, 0.0),
        world(1.0, 1.0, 0.0),
    );
    assert_eq!(livewire_mask(2, 2, &found), Ok(vec![1, 0, 1, 1]));
}

#[test]
fn a_seed_is_a_one_pixel_path() {
    let found = path(
        &[1.0, 2.0, 3.0, 4.0],
        world(1.0, 0.0, 0.0),
        world(1.0, 0.0, 0.0),
    );
    assert_eq!(found, vec![world(1.0, 0.0, 0.0)]);
}

#[test]
fn a_negative_zero_seed_is_the_origin() {
    let found = path(
        &[1.0, 1.0, 1.0, 1.0],
        world(-0.0, -0.0, 0.0),
        world(-0.0, -0.0, 0.0),
    );
    assert_eq!(found, vec![world(0.0, 0.0, 0.0)]);
}

#[test]
fn a_negative_zero_cost_is_not_negative() {
    let found = path(
        &[-0.0, 1.0, 1.0, 1.0],
        world(0.0, 0.0, 0.0),
        world(1.0, 0.0, 0.0),
    );
    assert_eq!(found, vec![world(0.0, 0.0, 0.0), world(1.0, 0.0, 0.0)]);
}

#[test]
fn a_negative_cost_is_degenerate() {
    assert_eq!(
        livewire_path::<World>(
            &[1.0, -1.0, 1.0, 1.0],
            2,
            2,
            world(0.0, 0.0, 0.0),
            world(1.0, 1.0, 0.0)
        ),
        Err(GeomError::Degenerate)
    );
    assert_eq!(
        livewire_path::<World>(
            &[1.0, f64::NAN, 1.0, 1.0],
            2,
            2,
            world(0.0, 0.0, 0.0),
            world(1.0, 1.0, 0.0)
        ),
        Err(GeomError::Frame)
    );
}

#[test]
fn an_empty_path_is_not_a_blank_mask() {
    assert_eq!(
        livewire_mask::<World>(2, 2, &[]),
        Err(GeomError::Degenerate)
    );
}

#[test]
fn a_fractional_index_is_degenerate() {
    assert_eq!(
        livewire_path::<World>(
            &[1.0, 1.0, 1.0, 1.0],
            2,
            2,
            world(0.5, 0.0, 0.0),
            world(1.0, 1.0, 0.0)
        ),
        Err(GeomError::Degenerate)
    );
}

#[test]
fn a_tie_keeps_the_lower_index() {
    let found = path(
        &[1.0, 1.0, 1.0, 1.0],
        world(0.0, 0.0, 0.0),
        world(1.0, 1.0, 0.0),
    );
    assert_eq!(
        found,
        vec![
            world(0.0, 0.0, 0.0),
            world(1.0, 0.0, 0.0),
            world(1.0, 1.0, 0.0)
        ]
    );
}

// F-263 phase 1, the reference cost and its 8-connected search. The golds
// are hand-computed from the `LivewireScissors.js` 123 to 278 transcription
// in `.claude/plans/F-263-design.md`, never from the implementation. The
// flat frame's per-step terms: the direction term is
// `TWO_THIRD_PI * (acos(0) + acos(0)) = 2/3` on the zero unit gradient,
// `dp` and `dq` being 0 whether or not the diagonal step scales them by
// 1/sqrt(2) before the acos, so an axis step costs
// `0.43/sqrt(2) + 0.43 + 0.11 * 2/3 = 0.8073892492435488` and a diagonal
// step `0.43 + 0.43 + 0.11 * 2/3 = 0.9333333333333333`. A path from
// (10,10) to (50,30) with `d` diagonals costs
// `d * 0.9333333333333333 + (60 - 2d) * 0.8073892492435488`, strictly
// decreasing in `d`, so the optimum takes all 20 diagonals and 20 axis
// steps: exactly 40 steps, 41 points, `20*sqrt(2) + 20` long.
mod f263_reference_cost {
    use ocelli_core::{Pt, World};
    use ocelli_geom::{GeomError, LivewireWindow, livewire_costs, livewire_search};

    fn world(x: f64, y: f64) -> Pt<World> {
        Pt::new(x, y, 0.0)
    }

    fn flat_window() -> LivewireWindow {
        // The whole 64 by 40 frame is the window, origin (0,0). A flat
        // frame has gmax 0, so the named `gmax == 0` rule makes the
        // gradient term 1 everywhere and the search still answers.
        LivewireWindow {
            width: 64,
            height: 40,
            origin_x: 0,
            origin_y: 0,
            frame_width: 64,
            frame_height: 40,
            gmax: 0.0,
        }
    }

    fn flat_grey() -> Vec<f64> {
        // (64 + 4) * (40 + 4) apron-inclusive cells of one constant.
        vec![0.5; 68 * 44]
    }

    #[test]
    fn the_flat_frame_answers_the_geometric_shortest_path() -> Result<(), GeomError> {
        let path = livewire_search(
            &flat_grey(),
            &flat_window(),
            world(10.0, 10.0),
            world(50.0, 30.0),
        )?;
        assert_eq!(path.len(), 41, "20 diagonal and 20 axis steps, 41 points");
        let mut length = 0.0;
        for pair in path.windows(2) {
            let (Some(a), Some(b)) = (pair.first(), pair.get(1)) else {
                continue;
            };
            length += ((b.x - a.x) * (b.x - a.x) + (b.y - a.y) * (b.y - a.y)).sqrt();
        }
        // 20*sqrt(2) + 20. P1-AC4 writes the plan literal
        // 48.284271247461902, whose shortest round-trip representation is
        // 48.2842712474619. Both parse to the same f64.
        assert!((length - 48.2842712474619).abs() < 1e-9, "length {length}");
        let first = path.first().ok_or(GeomError::Degenerate)?;
        assert_eq!((first.x, first.y), (10.0, 10.0));
        let last = path.get(40).ok_or(GeomError::Degenerate)?;
        assert_eq!((last.x, last.y), (50.0, 30.0));
        Ok(())
    }

    #[test]
    fn the_reference_nan_on_a_flat_frame_is_not_repeated() -> Result<(), GeomError> {
        // The reference's `1 - 0/0` makes every gradient NaN and finds no
        // path at all. The named improvement answers the geometric
        // shortest path, which the 41-point assertion above pins; this
        // case pins that the search runs at all on gmax 0.
        let field = livewire_costs(&flat_grey(), &flat_window(), world(0.0, 0.0))?;
        let cost = field.cost(world(63.0, 39.0))?;
        assert!(cost.is_finite(), "the far corner is reachable");
        Ok(())
    }

    #[test]
    fn the_step_edge_fixture_rides_the_boundary() -> Result<(), GeomError> {
        // A 6 by 6 frame, grey 1.0 when x + y >= 5 and 0.0 before. The
        // cells with x + y = 4 have dx = 1 and dy = -1, so the frame's
        // gmax is their root sum of squares sqrt(2), exactly the
        // `core::f64::consts::SQRT_2` constant, and their gradient cost is
        // 0: the anti-diagonal x + y = 4 is the cheap edge. Hand run of
        // the transcribed cost over the whole frame settles the optimum
        // from (0,5) to (5,0) as the ride along that edge: the two axis
        // steps 0.485 each, the edge-to-edge diagonals
        // 0.5033333333333333 each, and the step into the kernel-flagged
        // (2,2) cell 0.07333333333333333, total 2.5533333333333332,
        // against 4.2 for the straight anti-diagonal x + y = 5 route,
        // whose first step is 0.915, whose middle three are
        // 0.9333333333333333 each on the flat side with gradient cost 1,
        // and whose last rides the (5,0) copy of (4,0)'s edge gradient
        // at 0.485.
        //
        // P1-AC4's node comparison, run 2026-11-20 against the pinned
        // cornerstone3D 5.8.2 `LivewireScissors.js`
        // (tools/oracle/node_modules/@cornerstonejs/tools/dist/esm/,
        // `cat .../version.js` prints 5.8.2) in node over this fixture's
        // frame with the same anchors: `startSearch([0, 5])` then
        // `findPathToPoint([5, 0])` answers exactly
        // [0,5], [0,4], [1,3], [2,2], [3,1], [4,0], [5,0], the same
        // seven cells the assertions below pin, so the observed
        // point-set difference on the step edge is none. What differs is
        // the arithmetic that produced them: the reference's accumulated
        // Float32 costs along that path end at 2.553333282470703 against
        // the exact f64 2.5533333333333332, the 1/256 bucket rounding
        // and Float32 accumulation the plan's D14 names. On the flat
        // 64 by 40 frame with anchors (10,10) to (50,30) the same run
        // answers the bare goal [50,30] with an Infinity cost, no
        // searched route at all, the reference's `1 - 0/0` NaN gradient,
        // against this crate's 41-point geometric shortest path under
        // the `gmax == 0` rule, so on the flat frame the point sets
        // share only the goal. A point-set observation, not a timing.
        let window = LivewireWindow {
            width: 6,
            height: 6,
            origin_x: 0,
            origin_y: 0,
            frame_width: 6,
            frame_height: 6,
            // S2 makes gmax the frame's maximum gradient magnitude, here
            // the root sum of squares over dx = 1, dy = -1, which is
            // sqrt(2) exactly. `core::f64::consts::SQRT_2` is that same
            // f64, so every downstream cost keeps the hand-computed gold.
            gmax: core::f64::consts::SQRT_2,
        };
        let mut grey = Vec::new();
        for y in 0_u32..6 {
            for x in 0_u32..6 {
                grey.push(if x + y >= 5 { 1.0 } else { 0.0 });
            }
        }
        // The apron grows the buffer to (6 + 4) by (6 + 4); the frame is
        // the whole window, so the apron repeats the edge rows and columns
        // and no rule reads outside the frame.
        let mut padded = vec![0.0; 100];
        for y in 0_usize..6 {
            for x in 0_usize..6 {
                let cell = padded
                    .get_mut((y + 2) * 10 + (x + 2))
                    .ok_or(GeomError::Degenerate)?;
                *cell = grey.get(y * 6 + x).copied().ok_or(GeomError::Degenerate)?;
            }
        }
        let path = livewire_search(&padded, &window, world(0.0, 5.0), world(5.0, 0.0))?;
        let expected = [
            (0.0, 5.0),
            (0.0, 4.0),
            (1.0, 3.0),
            (2.0, 2.0),
            (3.0, 1.0),
            (4.0, 0.0),
            (5.0, 0.0),
        ];
        assert_eq!(path.len(), expected.len(), "the optimum rides the edge");
        for (point, want) in path.iter().zip(expected) {
            assert_eq!((point.x, point.y), want, "the boundary route");
        }
        // Four diagonal steps, which a 4-connected search cannot take.
        // P1-AC4 states the path contains the diagonal steps along the
        // boundary, and the search's path points are exact frame cells in
        // f64, so the step classification is an exact equality rule kept
        // through `total_cmp`.
        let diagonals = path.windows(2).fold(0_u32, |count, pair| {
            let (Some(a), Some(b)) = (pair.first(), pair.get(1)) else {
                return count;
            };
            if a.x.total_cmp(&b.x) != core::cmp::Ordering::Equal
                && a.y.total_cmp(&b.y) != core::cmp::Ordering::Equal
            {
                count + 1
            } else {
                count
            }
        });
        assert_eq!(diagonals, 4);
        Ok(())
    }

    #[test]
    fn the_snap_walks_toward_the_start() -> Result<(), GeomError> {
        // findMinNearby at delta 1 on the flat field settled from (0,0).
        // cost(2,2) is two diagonal steps, 2 * 0.9333333333333333 =
        // 1.8666666666666667, scoring 0.8 * 1.8666666666666667 + 0.2 * 0 =
        // 1.4933333333333334 against the initial minimum
        // 0.8 * 3 * 0.9333333333333333 = 2.24, and no other
        // square point scores lower, so the snap is (2,2).
        let field = livewire_costs(&flat_grey(), &flat_window(), world(0.0, 0.0))?;
        let snapped = field.snap(world(3.0, 3.0), 1)?;
        assert_eq!((snapped.x, snapped.y), (2.0, 2.0));
        // At the reference's default delta 2 the square reaches (1,1),
        // one diagonal step, 0.9333333333333333, scoring
        // 0.8 * 0.9333333333333333 + 0.2 * (1 - 4/2/2) =
        // 0.7466666666666667, which beats (2,2)'s
        // 0.8 * 1.8666666666666667 + 0.2 * 0.5 = 1.5933333333333333.
        let wide = field.snap(world(3.0, 3.0), 2)?;
        assert_eq!((wide.x, wide.y), (1.0, 1.0));
        Ok(())
    }

    #[test]
    fn the_window_past_the_cap_refuses_before_any_allocation() {
        // The D3 cap: 62 * w * h + 8 * ((w+4)*(h+4) - w*h) <= 134217728.
        // At the 1471 square that is 62 * 2163841 + 8 * 11784 =
        // 134158142 + 94272 = 134252414, over the 128 MiB bound, so the
        // 1471-square window refuses. The 1470 square gives
        // 62 * 2160900 + 8 * 11776 = 133975800 + 94208 = 134070008, inside
        // the bound, and running it is the deferred P1-AC14 measurement,
        // not this suite's.
        let window = LivewireWindow {
            width: 1471,
            height: 1471,
            origin_x: 0,
            origin_y: 0,
            frame_width: 1471,
            frame_height: 1471,
            gmax: 0.0,
        };
        // (1471 + 4) squared cells, the length the buffer check would
        // want, so the only refusal left is the cap.
        let grey = vec![0.5; 1475 * 1475];
        assert!(matches!(
            livewire_costs(&grey, &window, world(0.0, 0.0)),
            Err(GeomError::Degenerate)
        ));
    }

    #[test]
    fn a_window_leaving_the_frame_refuses() {
        let window = LivewireWindow {
            width: 8,
            height: 8,
            origin_x: 60,
            origin_y: 0,
            frame_width: 64,
            frame_height: 40,
            gmax: 0.0,
        };
        let grey = vec![0.5; 12 * 12];
        assert!(matches!(
            livewire_costs(&grey, &window, world(0.0, 0.0)),
            Err(GeomError::Degenerate)
        ));
    }

    #[test]
    fn a_wrong_grey_length_refuses() {
        let grey = vec![0.5; 68 * 43];
        assert!(matches!(
            livewire_costs(&grey, &flat_window(), world(0.0, 0.0)),
            Err(GeomError::Degenerate)
        ));
    }

    #[test]
    fn an_out_of_range_start_refuses_degenerate() -> Result<(), GeomError> {
        // Review S1's second arm, at the seam the route's mapping
        // translates: an out-of-range start is `GeomError::Degenerate`,
        // the variant `examples/folder-viewer/src/measure.rs` maps to
        // `PreviewError::Degenerate`, never a window-cap blame. The
        // route itself cannot place an anchor outside its own window
        // (the window is the anchors' bounding box grown by 32 and
        // clamped to the frame), so this is the input the mapping's
        // Degenerate arm names, pinned where it is produced.
        assert!(matches!(
            livewire_costs(&flat_grey(), &flat_window(), world(64.0, 0.0)),
            Err(GeomError::Degenerate)
        ));
        assert!(matches!(
            livewire_costs(&flat_grey(), &flat_window(), world(0.0, 40.0)),
            Err(GeomError::Degenerate)
        ));
        Ok(())
    }

    #[test]
    fn the_snap_tie_keeps_the_transcription_order() -> Result<(), GeomError> {
        // D4's exact tie. A flat frame cannot hold one: its settled
        // values are `min(x, y) * diagonal + |x - y| * axis`, and the two
        // cells of any equal-value mirror pair are always beaten by the
        // diagonal cell nearer the start that their snap square then
        // also holds, so the tie is crafted on a non-flat frame, the
        // review's own prescription.
        //
        // A 16 by 16 frame, grey 1.0 when x + y >= 18 and 0.0 before.
        // The transition cells x + y = 17 carry dx = 1 and dy = -1, so
        // the frame's gmax is sqrt(2) and their stored gradient is 0:
        // the anti-diagonal x + y = 17 is the cheap ridge. The window is
        // 11 by 11 at origin (2,2), frame columns and rows 2 to 12, so
        // the apron-inclusive buffer is (11 + 4) squared cells whose
        // index (x, y) is the frame cell itself, and no window cell sits
        // on the frame's two-pixel Laplace border. The search starts at
        // frame (10,10), local (8,8), on the bright side.
        //
        // The snap square is delta 2 about local (5,5), frame (7,7),
        // local columns and rows 3 to 7. Exactly two ridge cells lie in
        // it, frame (8,9) and (9,8), local (6,7) and (7,6): the square's
        // far corner straddles the ridge at that mirror pair. Each is
        // settled by one axis step on flat ground, frame (9,10) and
        // (10,9), at the flat axis cost 0.8073892492435488, then one
        // diagonal step onto the ridge at 0.43 * 0 + 0.43 * 0 +
        // 0.11 * direction = 0.03666666666666667, where the entering
        // cell's stored gradient is 0, its Laplace kernel value 7
        // exceeds the 0.33 threshold so its flag is 0, dp is 0 and dq is
        // the unit gradient's root two scaled by 1/sqrt(2) and clamped
        // to 1, so the acos pair is acos(0) + acos(1), exact on every
        // libm. The kernel value is recomputed from the plan's
        // transcribed 5 by 5 kernel at frame (8,9): the bright taps over
        // the grey 1 when x + y >= 18 field are p23 (weight 2), p24,
        // p32 (weight 2), p33 and p42, which sum to 7. The two chains
        // add the same two values in the same
        // order, so the settled distances are bitwise equal,
        // 0.8440559159102154.
        //
        // Both cells sit at manhattan 3 from the centre, so both score
        // 0.8 * 0.8440559159102154 + 0.2 * 0.25 = 0.7252447327281725, an
        // exact tie and the square's joint minimum: the centre's own
        // initial minimum is 0.8 * 2.1364451651537646 =
        // 1.7091561321230118, and the next candidate, the flat cell
        // frame (9,9) one diagonal step from the start at
        // 0.9333333333333333 with manhattan 4, scores 0.7466666666666667.
        //
        // The transcription's order, x outer and y inner with strict
        // less-than, visits local (6,7) at offset x 1 before local (7,6)
        // at offset x 2 and keeps it, so the snap answers frame (8,9),
        // the transcription's cell. With the loops swapped, y outer and
        // x inner, local (7,6) at offset y 1 is visited first and would
        // win, so this assertion is red if the loops swap. That reverted
        // order was simulated over this exact field, not run from this
        // tree.
        let window = LivewireWindow {
            width: 11,
            height: 11,
            origin_x: 2,
            origin_y: 2,
            frame_width: 16,
            frame_height: 16,
            gmax: core::f64::consts::SQRT_2,
        };
        // (11 + 4) squared apron cells; with the origin at (2,2) the
        // buffer index (x, y) is the frame cell (x, y) itself.
        let mut grey = Vec::with_capacity(15 * 15);
        for y in 0_u32..15 {
            for x in 0_u32..15 {
                grey.push(if x + y >= 18 { 1.0 } else { 0.0 });
            }
        }
        let field = livewire_costs(&grey, &window, world(8.0, 8.0))?;
        let winner = field.cost(world(6.0, 7.0))?;
        let loser = field.cost(world(7.0, 6.0))?;
        // The tie is exact by construction, so the bit patterns are compared
        // rather than the values, which keeps the assertion a tie and not a tolerance.
        assert_eq!(
            winner.to_bits(),
            loser.to_bits(),
            "the mirror pair settles bitwise equal"
        );
        // The gold is compared the way the flat-frame length is at the top of
        // this file, within 1e-12 of the hand-computed value.
        assert!(
            (winner - 0.8440559159102154).abs() < 1e-12,
            "one axis step then the ridge step, got {winner}"
        );
        let snapped = field.snap(world(5.0, 5.0), 2)?;
        assert_eq!(
            (snapped.x, snapped.y),
            (6.0, 7.0),
            "the x-outer, y-inner, strict less-than order keeps the transcription's cell"
        );
        Ok(())
    }
}
