//! Which row of a GPU cell holds the cell's one surface, and what
//! each request does to it, F-253 slice 4's fix round 1. The canvas module
//! compiles only for wasm32, so the answers live here, host-compiled and
//! pure, and the wasm32 glue applies them, the `canvas_rejection` pattern:
//! the host rows drive every transition, and the table's wasm32 sites are
//! the machine's one application, not a second decision.
//!
//! A GPU cell owns two render rows, its plane row and, from its first slab
//! request, its slab row, and one surface that binds to exactly one of
//! them, the plan's ownership rule. The state table
//! (`F-253-design.md:527-545`) names the transitions and the refusals, and
//! the lead rulings after slice 4 review pass 1 name the machine: which row
//! holds the surface, whether a request moves it, when it moves back, which
//! row a resize or a window change targets, and how `surface_on_slab`
//! changes across rebind and recovery.

/// One of the render rows a GPU cell owns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SurfaceRow {
    /// The cell's plane row, registered at the attach, F-203's stored row.
    Plane,
    /// The cell's slab row, registered at the cell's first slab request
    /// through `register_volume_slab_row`, AC15.
    Slab,
    /// The orthographic 3D volume row, admitted before taking the surface.
    #[cfg_attr(
        not(any(test, feature = "volume-worker")),
        expect(dead_code, reason = "only the volume worker can admit a ray row")
    )]
    Ray,
    /// The opaque 3D solid row, admitted before taking the surface.
    #[cfg_attr(
        not(any(test, feature = "volume-worker")),
        expect(dead_code, reason = "only the volume worker can admit a solid row")
    )]
    Solid,
}

/// What a surface move request plans, the state machine's answer to
/// "whether a request moves it".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(any(test, feature = "volume-worker"))]
pub(crate) enum MovePlan {
    /// The surface already sits on the requested row, the no-op the
    /// repeated slab request and the plane path's every draw take.
    Stay,
    /// The surface moves to the named row, then the request draws there.
    Move { to: SurfaceRow },
    /// A move involving a 3D row preserves the exact prior row on refusal.
    MoveWithRollback { from: SurfaceRow, to: SurfaceRow },
    /// A slab request on a cell with no slab row, the first request
    /// registering nothing when the graph is full, plan row 538: the
    /// refusal keeps the plane and its row on the surface.
    RefusedNoSlabRow,
    /// A ray request on a cell with no admitted ray row.
    RefusedNoRayRow,
    /// A request for a solid surface with no admitted mesh row.
    RefusedNoSolidRow,
}

#[cfg(any(test, feature = "volume-worker"))]
impl MovePlan {
    /// Whether the plan moves the surface at all, the answer
    /// `volume_move_surface` reports so a caller knows whether its own
    /// request moved the surface, D3's lead ruling after slice 4 review
    /// pass 1.
    #[cfg(test)]
    pub(crate) fn moves_surface(self) -> bool {
        self.destination().is_some()
    }

    /// The destination to bind, if this plan moves the surface.
    pub(crate) fn destination(self) -> Option<SurfaceRow> {
        match self {
            Self::Move { to } | Self::MoveWithRollback { to, .. } => Some(to),
            Self::Stay
            | Self::RefusedNoSlabRow
            | Self::RefusedNoRayRow
            | Self::RefusedNoSolidRow => None,
        }
    }

    /// Which row a refusal after the request's own move restores the
    /// surface to, D3: the move back happens only when the request moved
    /// it, and it moves back off the slab row the request had claimed. A
    /// refusal on a cell already showing its slab leaves the slab showing,
    /// the state table's "Refusal keeps the last drawn slab"
    /// (`F-253-design.md:532`), and the worker, the controls and the
    /// canvas agree. A plane request's own move already left the surface
    /// on the row the request wanted, so its refusal keeps F-203's plane
    /// refusal semantics, plan row 535, no second move. `None` is no
    /// restoration: a stayed surface is already where the request wanted
    /// it, and a refused request before any move never left the row it
    /// was on.
    pub(crate) fn refusal_restores(self) -> Option<SurfaceRow> {
        match self {
            MovePlan::Move {
                to: SurfaceRow::Slab,
            } => Some(SurfaceRow::Plane),
            MovePlan::MoveWithRollback { from, .. } => Some(from),
            MovePlan::Move { .. }
            | MovePlan::Stay
            | MovePlan::RefusedNoSlabRow
            | MovePlan::RefusedNoRayRow
            | MovePlan::RefusedNoSolidRow => None,
        }
    }
}

/// The plan for re-attaching a canvas to a cell that already has a row,
/// S6's lead ruling after slice 4 review pass 1: a re-attach either keeps
/// the slab row id or releases its graph slot, never one of the eight
/// slots leaked with the id dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReattachPlan {
    /// The surface was on the plane row, so the slab row is unbound and
    /// the new surface binds beside it, the id kept for AC15's reuse.
    KeepSlabRow,
    /// The surface was on the slab row, so the old surface holds the slab
    /// row's graph slot. The slot is released through `remove` and the id
    /// cleared, a later slab request registering a fresh row.
    ReleaseSlabRow,
}

impl ReattachPlan {
    /// Which row holds the surface after the re-attach, N4's lead ruling
    /// after slice 4 review pass 2: either way the new surface binds to
    /// the plane row, so the flag the table keeps says plane, the
    /// machine's answer rather than a literal at both arms.
    pub(crate) fn holds_after(self) -> SurfaceRow {
        SurfaceRow::Plane
    }
}

/// A GPU cell's surface bookkeeping, one cell of the canvas table.
///
/// The invariant the glue keeps: `on_slab` true implies `has_slab_row`
/// true, a surface never sits on a row the table does not name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SurfaceState {
    held: SurfaceRow,
    /// Whether the cell's slab row is registered, the canvas table's
    /// `slab.is_some()`.
    has_slab_row: bool,
    has_ray_row: bool,
    has_solid_row: bool,
}

impl SurfaceState {
    /// The state a canvas table row carries, read from its two fields.
    #[cfg(any(test, feature = "volume-worker"))]
    pub(crate) fn new(on_slab: bool, has_slab_row: bool) -> Self {
        let held = if on_slab {
            SurfaceRow::Slab
        } else {
            SurfaceRow::Plane
        };
        Self::with_rows(held, has_slab_row, false)
    }

    /// The active row and the alternate rows that have been admitted.
    pub(crate) fn with_rows(held: SurfaceRow, has_slab_row: bool, has_ray_row: bool) -> Self {
        Self {
            held,
            has_slab_row,
            has_ray_row,
            has_solid_row: false,
        }
    }

    /// Record a staged solid row before it may take the visible target.
    pub(crate) fn with_solid_row(self, staged: bool) -> Self {
        Self {
            has_solid_row: staged,
            ..self
        }
    }

    /// Which row holds the surface, the machine's first answer. It is the
    /// row a resize reconfigures, AC24's "the row that holds it", and the
    /// row a window change calls `set_voi` on, plan row 534: a slab cell's
    /// window change reaches the slab row, a plane cell's its plane row.
    pub(crate) fn holds(self) -> SurfaceRow {
        self.held
    }

    /// The plan for re-attaching a canvas to this cell, S6's lead ruling
    /// after slice 4 review pass 1: the slab row id is kept or its graph
    /// slot is released, never a slot leaked with the id dropped.
    pub(crate) fn reattach_plan(self) -> ReattachPlan {
        if self.held == SurfaceRow::Slab {
            ReattachPlan::ReleaseSlabRow
        } else {
            ReattachPlan::KeepSlabRow
        }
    }
}

#[cfg(any(test, feature = "volume-worker"))]
impl SurfaceState {
    /// Whether the surface sits on the slab row.
    pub(crate) fn on_slab(self) -> bool {
        self.held == SurfaceRow::Slab
    }

    /// The plan for a request that wants the surface on the slab row
    /// (`to_slab`, a slab draw or an admitted slab re-show) or back on the
    /// plane row (`to_slab` false, a plane draw).
    #[cfg(test)]
    pub(crate) fn move_plan(self, to_slab: bool) -> MovePlan {
        let to = if to_slab {
            SurfaceRow::Slab
        } else {
            SurfaceRow::Plane
        };
        self.move_to(to)
    }

    /// Plan a move to a specific registered row.
    pub(crate) fn move_to(self, to: SurfaceRow) -> MovePlan {
        if to == SurfaceRow::Slab && !self.has_slab_row {
            return MovePlan::RefusedNoSlabRow;
        }
        if to == SurfaceRow::Ray && !self.has_ray_row {
            return MovePlan::RefusedNoRayRow;
        }
        if to == SurfaceRow::Solid && !self.has_solid_row {
            return MovePlan::RefusedNoSolidRow;
        }
        if self.held == to {
            return MovePlan::Stay;
        }
        if matches!(self.held, SurfaceRow::Ray | SurfaceRow::Solid)
            || matches!(to, SurfaceRow::Ray | SurfaceRow::Solid)
        {
            return MovePlan::MoveWithRollback {
                from: self.held,
                to,
            };
        }
        MovePlan::Move { to }
    }

    /// The state after the plan's move ran, the graph's own contract that
    /// a refused move leaves the surface where it was reaching the caller
    /// only through the plan it asked for.
    pub(crate) fn after_move(self, plan: MovePlan) -> Self {
        Self {
            held: plan.destination().unwrap_or(self.held),
            ..self
        }
    }

    /// The state after the recovery driver's re-attach bound the rebuilt
    /// surface, D2's lead ruling after slice 4 review pass 1. The recovery
    /// half is `install_recovered`, which leaves no row of the graph
    /// bound, the table's flag stale until the rebind lands, so the
    /// rebind's own transition is the one the table applies: the surface
    /// binds to the plane row before any re-show draw, `surface_on_slab`
    /// false whatever it said at the loss, and the slab re-show's move
    /// then acts on the row that holds the surface.
    pub(crate) fn after_rebind(self) -> Self {
        Self {
            held: SurfaceRow::Plane,
            ..self
        }
    }

    /// Whether a window change marks the plane row's chain stale, D1's
    /// lead ruling after slice 4 review pass 1. The window change applies
    /// its chain to the row that holds the surface only, so while the
    /// slab row holds it the plane row's chain is still the old window's,
    /// and the mark makes the next plane draw apply the new chain before
    /// its show, the quietly wrong pixel the review found. While the
    /// plane row holds the surface the change reached the plane row
    /// itself, and no mark is needed.
    pub(crate) fn marks_plane_chain_stale(self) -> bool {
        self.held != SurfaceRow::Plane
    }
}

/// The host rows. Every transition the lead ruling names drives the
/// machine here, one row per transition, the expected values read from the
/// plan's state table (`F-253-design.md:527-545`) and the lead rulings
/// after slice 4 review pass 1, never from the glue. The rows that encode
/// the round 1 fixes (D2, D3, S6) were written first and seen red against
/// the machine's first cut, which mirrored today's glue.
#[cfg(test)]
mod rows {
    use super::{MovePlan, ReattachPlan, SurfaceRow, SurfaceState};

    #[test]
    fn an_unregistered_ray_cannot_take_the_visible_surface() {
        let slab = SurfaceState::with_rows(SurfaceRow::Slab, true, false);
        let plan = slab.move_to(SurfaceRow::Ray);
        assert_eq!(plan, MovePlan::RefusedNoRayRow);
        assert_eq!(slab.after_move(plan), slab);
    }

    #[test]
    fn refused_draw_restores_the_surface_from_which_it_moved() {
        for (before, target) in [
            (SurfaceRow::Plane, SurfaceRow::Ray),
            (SurfaceRow::Slab, SurfaceRow::Ray),
            (SurfaceRow::Ray, SurfaceRow::Slab),
            (SurfaceRow::Ray, SurfaceRow::Plane),
        ] {
            let state = SurfaceState::with_rows(before, true, true);
            let plan = state.move_to(target);
            assert_eq!(plan.refusal_restores(), Some(before));
            let moved = state.after_move(plan);
            assert_eq!(moved.holds(), target);
            let rollback = moved.move_to(before);
            assert_eq!(moved.after_move(rollback), state);
        }
    }

    #[test]
    fn an_unstaged_or_refused_solid_candidate_keeps_the_previous_surface() {
        let plane = SurfaceState::with_rows(SurfaceRow::Plane, true, true);
        let unstaged = plane.move_to(SurfaceRow::Solid);
        assert_eq!(unstaged, MovePlan::RefusedNoSolidRow);
        assert_eq!(plane.after_move(unstaged), plane);
        for (from, to) in [
            (SurfaceRow::Plane, SurfaceRow::Solid),
            (SurfaceRow::Slab, SurfaceRow::Solid),
            (SurfaceRow::Ray, SurfaceRow::Solid),
            (SurfaceRow::Solid, SurfaceRow::Plane),
            (SurfaceRow::Solid, SurfaceRow::Slab),
            (SurfaceRow::Solid, SurfaceRow::Ray),
        ] {
            let before = SurfaceState::with_rows(from, true, true).with_solid_row(true);
            let plan = before.move_to(to);
            assert_eq!(plan.refusal_restores(), Some(from));
            let candidate = before.after_move(plan);
            assert_eq!(candidate.holds(), to);
            assert_eq!(candidate.after_move(candidate.move_to(from)), before);
        }
        let solid = SurfaceState::with_rows(SurfaceRow::Solid, true, true).with_solid_row(true);
        assert_eq!(solid.move_to(SurfaceRow::Solid), MovePlan::Stay);
        assert_eq!(solid.after_rebind().holds(), SurfaceRow::Plane);
    }

    /// Plan row 531: a slab request on a plane cell moves the surface to
    /// the slab row before the draw.
    #[test]
    fn a_slab_request_moves_the_surface_from_the_plane_row_to_the_slab_row() {
        let plane_cell = SurfaceState::new(false, true);
        let plan = plane_cell.move_plan(true);
        assert_eq!(
            plan,
            MovePlan::Move {
                to: SurfaceRow::Slab
            },
            "the first slab request moves the surface to the slab row"
        );
        assert!(plan.moves_surface(), "the move is this request's own");
        let slab_cell = plane_cell.after_move(plan);
        assert_eq!(slab_cell.holds(), SurfaceRow::Slab);
        assert!(slab_cell.on_slab(), "the flag follows the move");
    }

    /// Plan row 535: a plane request moves the surface back, F-203's plane
    /// drawn on the plane row.
    #[test]
    fn a_plane_request_moves_the_surface_back_to_the_plane_row() {
        let slab_cell = SurfaceState::new(true, true);
        let plan = slab_cell.move_plan(false);
        assert_eq!(
            plan,
            MovePlan::Move {
                to: SurfaceRow::Plane
            },
            "thickness to 0 moves the surface back to the plane row"
        );
        let plane_cell = slab_cell.after_move(plan);
        assert_eq!(plane_cell.holds(), SurfaceRow::Plane);
        assert!(!plane_cell.on_slab(), "the flag follows the move back");
    }

    /// Plan row 536: an equal request repeated is not an error and moves
    /// nothing, `slab_stagings` unchanged.
    #[test]
    fn a_repeated_slab_request_stays_on_the_slab_row() {
        let slab_cell = SurfaceState::new(true, true);
        let plan = slab_cell.move_plan(true);
        assert_eq!(plan, MovePlan::Stay, "the cell is already on its slab row");
        assert!(!plan.moves_surface(), "no move is the request's own");
        assert_eq!(
            slab_cell.after_move(plan),
            slab_cell,
            "a stay changes no field"
        );
        assert_eq!(slab_cell.holds(), SurfaceRow::Slab);
    }

    /// Plan row 531's refusal column and D3's plane-cell half: a refused
    /// slab draw on a cell that was showing its plane moves the surface
    /// back, the request having moved it to the slab row first.
    #[test]
    fn a_refused_slab_request_from_a_plane_cell_moves_back_to_the_plane_row() {
        let plane_cell = SurfaceState::new(false, true);
        let plan = plane_cell.move_plan(true);
        assert_eq!(
            plan.refusal_restores(),
            Some(SurfaceRow::Plane),
            "the request moved the surface, so its refusal moves it back"
        );
        let drawn = plane_cell.after_move(plan);
        assert_eq!(
            drawn.holds(),
            SurfaceRow::Slab,
            "the move ran before the draw"
        );
        let restored = drawn.after_move(MovePlan::Move {
            to: SurfaceRow::Plane,
        });
        assert_eq!(
            restored.holds(),
            SurfaceRow::Plane,
            "the plane row keeps the last usable view"
        );
    }

    /// S3's lead ruling after slice 4 review pass 2: the re-show driver's
    /// failure arm keeps the plan its own `MoveToSlab` step gave and asks
    /// that plan's `refusal_restores`, never a second decision, and the
    /// answer names the plane row. A refused move back is the arm's own
    /// best effort: the refusal still lands and the plane fallback still
    /// draws, the worker halves the S5 row pins, the fallback drawing the
    /// entry's plane on the plane row the recovery rebind bound.
    /// Red when the kept plan's answer names nothing, the driver then
    /// leaving the surface on the slab row the failed draw claimed.
    #[test]
    fn the_reshow_failure_asks_the_plan_its_own_move_gave() {
        let plane_cell = SurfaceState::new(false, true);
        let plan = plane_cell.move_plan(true);
        assert_eq!(
            plan,
            MovePlan::Move {
                to: SurfaceRow::Slab
            },
            "the driver's own MoveToSlab moved the surface"
        );
        assert_eq!(
            plan.refusal_restores(),
            Some(SurfaceRow::Plane),
            "the kept plan's answer names the move back"
        );
        let restored = plane_cell.after_move(plan).after_move(MovePlan::Move {
            to: SurfaceRow::Plane,
        });
        assert_eq!(
            restored.holds(),
            SurfaceRow::Plane,
            "the move back leaves the surface where the fallback draws"
        );
    }

    /// Plan row 532's refusal column, "Refusal keeps the last drawn slab",
    /// and D3: a refused request on a cell already showing its slab moves
    /// nothing, the request having moved nothing, so the worker, the
    /// controls and the canvas agree. Red on the first cut, whose
    /// unconditional restoration is today's glue.
    #[test]
    fn a_refused_request_from_a_slab_cell_leaves_the_surface_on_the_slab_row() {
        let slab_cell = SurfaceState::new(true, true);
        let plan = slab_cell.move_plan(true);
        assert_eq!(plan, MovePlan::Stay, "the repeated request moves nothing");
        assert_eq!(
            plan.refusal_restores(),
            None,
            "D3: the move back happens only when this request moved the surface"
        );
        assert_eq!(
            slab_cell.holds(),
            SurfaceRow::Slab,
            "the slab keeps showing"
        );
    }

    /// Plan row 536's plane-side twin: a plane draw on a cell already on
    /// its plane row moves nothing, the plane path's every draw taking
    /// the no-op, the mode-switch bookkeeping agreeing with the position.
    #[test]
    fn a_plane_request_on_a_plane_cell_stays_on_the_plane_row() {
        let plane_cell = SurfaceState::new(false, true);
        let plan = plane_cell.move_plan(false);
        assert_eq!(plan, MovePlan::Stay, "the cell is already on its plane row");
        assert!(!plan.moves_surface(), "no move is the request's own");
        assert_eq!(
            plane_cell.after_move(plan),
            plane_cell,
            "a stay changes no field"
        );
        assert_eq!(plane_cell.holds(), SurfaceRow::Plane);
    }

    /// Plan rows 531 and 538: a slab request from a cell with no slab row,
    /// the first request refusing `slab-capacity` on a full graph, keeps
    /// the plane and its row on the surface, no move ever run.
    #[test]
    fn a_first_slab_request_on_a_cell_with_no_slab_row_refuses_before_any_move() {
        let plane_cell = SurfaceState::new(false, false);
        let plan = plane_cell.move_plan(true);
        assert_eq!(plan, MovePlan::RefusedNoSlabRow);
        assert!(!plan.moves_surface(), "the refusal precedes any move");
        assert_eq!(
            plan.refusal_restores(),
            None,
            "nothing moved, so nothing restores"
        );
        assert_eq!(
            plane_cell.after_move(plan),
            plane_cell,
            "the plane keeps the surface"
        );
    }

    /// AC24 and plan row 534: a resize and a window change on a plane
    /// cell both reach the plane row, the row that holds the surface, the
    /// plane path's own `set_voi` row. One assertion carries both
    /// targeting questions, N5's lead ruling after slice 4 review pass 2
    /// folding the rows that asserted the same answer twice.
    #[test]
    fn a_resize_and_a_window_change_on_a_plane_cell_target_the_plane_row() {
        let plane_cell = SurfaceState::new(false, true);
        assert_eq!(
            plane_cell.holds(),
            SurfaceRow::Plane,
            "the resize and the window change target the plane row"
        );
    }

    /// AC24 and plan row 534, the slab cell's half: a resize and a window
    /// change on a slab cell both reach the slab row, the row holding the
    /// surface between the slab draw and the plane draw, so the slab
    /// redraws under the new window and no stale plane window survives
    /// the move back, D1's ruling's targeting half.
    #[test]
    fn a_resize_and_a_window_change_on_a_slab_cell_target_the_slab_row() {
        let slab_cell = SurfaceState::new(true, true);
        assert_eq!(
            slab_cell.holds(),
            SurfaceRow::Slab,
            "the resize and the window change target the slab row"
        );
    }

    /// D1's lead ruling after slice 4 review pass 1, the stale-mark half:
    /// a window change while the slab row holds the surface marks the
    /// plane row's chain stale, so the next plane draw applies the new
    /// window before its show, and a window change on a plane cell marks
    /// nothing, the change having reached the plane row itself. The
    /// ruling's red row is the GPU row that drives the mark end to end
    /// and reads the plane's pixels under the new window.
    #[test]
    fn a_window_change_while_the_slab_holds_the_surface_marks_the_plane_chain_stale() {
        let slab_cell = SurfaceState::new(true, true);
        assert!(
            slab_cell.marks_plane_chain_stale(),
            "the plane row's chain is the old window's, so the next plane \
             draw must apply the new chain"
        );
        let plane_cell = SurfaceState::new(false, true);
        assert!(
            !plane_cell.marks_plane_chain_stale(),
            "the change reached the plane row, so no mark is needed"
        );
    }

    /// D2's lead ruling after slice 4 review pass 1, the full sequence the
    /// ruling names: a loss on a slab cell, then the rebind, then the
    /// re-show, then a resize, then a plane draw. Red on the first cut,
    /// whose rebind leaves the flag standing as today's glue does.
    #[test]
    fn a_device_loss_on_a_slab_cell_rebinds_to_the_plane_row_then_redraws() {
        let slab_cell = SurfaceState::new(true, true);
        // install_recovered leaves no row bound, the flag stale until the
        // rebind lands. The rebind binds the rebuilt surface to the plane
        // row, so the flag says plane whatever it said at the loss.
        let rebound = slab_cell.after_rebind();
        assert!(
            !rebound.on_slab(),
            "D2: surface_on_slab is false after the rebind, the surface being on the plane row"
        );
        assert_eq!(rebound.holds(), SurfaceRow::Plane);
        // The admitted re-show's move then acts on the row that holds the
        // surface: plane to slab, not the early no-op that left the slab
        // row drawing nothing.
        let reshow = rebound.move_plan(true);
        assert_eq!(
            reshow,
            MovePlan::Move {
                to: SurfaceRow::Slab
            },
            "the re-show's move runs, the flag no longer lying about the position"
        );
        let shown = rebound.after_move(reshow);
        // The resize during the slab view reconfigures the row that holds
        // the surface, the same answer the slab draw's move left, N5's
        // fold of the twice-asserted holds.
        assert_eq!(
            shown.holds(),
            SurfaceRow::Slab,
            "the slab view holds the surface, so the resize targets the \
             slab row"
        );
        // The next plane draw moves the surface back and draws.
        let plane_draw = shown.move_plan(false);
        assert_eq!(
            plane_draw,
            MovePlan::Move {
                to: SurfaceRow::Plane
            },
            "the plane draw's move back runs against the bound slab row"
        );
        assert_eq!(shown.after_move(plane_draw).holds(), SurfaceRow::Plane);
    }

    /// S2's lead ruling after slice 4 review pass 2: the flag clears at
    /// the bind itself, so a rebind step failing after it, the stored
    /// rebind or the slab row's, leaves the flag false. This row pins the
    /// machine's own answer: `after_rebind` clears `on_slab` whatever it
    /// said at the loss, and the re-show's move then acts on the plane
    /// row the bind bound. The step that applies the answer is the
    /// host-compiled `rebind_loop` in `volume.rs`, which canvas.rs calls
    /// with its wasm32 steps, S2's lead ruling after slice 4 review pass
    /// 3 and S1's after pass 4, and that placement's red is that loop's
    /// own row, `the_rebind_flag_resets_at_the_bind_step_inside_the_loop`,
    /// which runs the same host function over a failing step closure.
    #[test]
    fn a_rebind_step_failing_after_the_bind_leaves_the_flag_false() {
        let slab_cell = SurfaceState::new(true, true);
        // The bind step: the rebuilt surface binds to the plane row, so
        // the flag says plane whatever it said at the loss.
        let bound = slab_cell.after_rebind();
        assert!(
            !bound.on_slab(),
            "the flag clears at the bind, the surface being on the plane \
             row"
        );
        // A later step refuses, the stored rebind or the slab row's: the
        // state stands where the bind left it, and the re-show's move acts
        // on the plane row.
        let reshow = bound.move_plan(true);
        assert_eq!(
            reshow,
            MovePlan::Move {
                to: SurfaceRow::Slab
            },
            "the re-show's move runs against the row the bind bound"
        );
        assert_eq!(bound.after_move(reshow).holds(), SurfaceRow::Slab);
    }

    /// S6's lead ruling, the plane-state half: re-attaching a canvas while
    /// the plane row holds the surface keeps the slab row id, the slab row
    /// being unbound, AC15's reuse preserved. Red on the first cut, which
    /// drops the id as today's glue does.
    #[test]
    fn a_reattach_while_the_plane_holds_the_surface_keeps_the_slab_row() {
        let plane_cell = SurfaceState::new(false, true);
        assert_eq!(
            plane_cell.reattach_plan(),
            ReattachPlan::KeepSlabRow,
            "the slab row is unbound, so the id is kept"
        );
        assert_eq!(
            plane_cell.reattach_plan().holds_after(),
            SurfaceRow::Plane,
            "either way the new surface binds to the plane row, N4's answer"
        );
    }

    /// S6's lead ruling, the slab-state half: re-attaching a canvas while
    /// the slab row holds the old surface releases that row's graph slot
    /// and clears the id, a later slab request registering a fresh row.
    /// Red on the first cut, which drops the id and leaks the slot.
    #[test]
    fn a_reattach_while_the_slab_holds_the_surface_releases_the_slab_row_slot() {
        let slab_cell = SurfaceState::new(true, true);
        assert_eq!(
            slab_cell.reattach_plan(),
            ReattachPlan::ReleaseSlabRow,
            "the old surface holds the slot, so the slot is released"
        );
    }
}
