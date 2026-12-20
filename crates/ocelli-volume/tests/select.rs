//! F-120. Frustum and level of detail brick selection fixtures.
//!
//! No DICOM section specifies a frustum or a level rule. HLD section 30
//! says level selection compares projected voxel size against screen pixel
//! size, and the F-120 plan fixes the comparator: the coarsest level whose
//! longest projected voxel edge is at most one device pixel.
//!
//! The patient basis is PS3.3 C.7.6.2.1.1: the origin is the centre of
//! voxel zero, the direction columns are the row, column and normal
//! cosines, and voxel `i` sits at `origin + sum(col_k * spacing_k * i_k)`.
//! A brick's region is its cells widened by one cell, F-296, because the
//! ray's shading gradient reads a neighbouring brick:
//! `[o - 1.5, o + e + 0.5]` at its own level, mapped to level 0 by F-119
//! decision 12,
//! `u = (c + 0.5) * dims_0 / dims_k - 0.5`.
//!
//! Every expected key below is worked by hand in millimetres. None is read
//! from the selector.

use glam::DVec3;
use ocelli_cache::{BrickKey, VolumeId};
use ocelli_core::Pt;
use ocelli_volume::{
    Footprint, Level, SelectError, SlicePresence, ViewBox, Volume, VoxelKind, VoxelStore,
};

const ID: VolumeId = VolumeId(7);

/// A volume carrying only geometry. Selection never reads samples, so the
/// store holds level 0 and the coarser entries are geometry alone.
fn geometry(dims: [u32; 3], spacing: [f64; 3], coarse: &[[u32; 3]]) -> Volume {
    let mut levels = vec![Level {
        dims,
        spacing,
        offset: 0,
    }];
    for &child in coarse {
        // spacing_k = spacing_0 * dims_0 / dims_k, F-119's `scaled`.
        let mut level = spacing;
        for ((step, full), coarse) in level.iter_mut().zip(dims).zip(child) {
            *step = *step * f64::from(full) / f64::from(coarse);
        }
        levels.push(Level {
            dims: child,
            spacing: level,
            offset: 0,
        });
    }
    Volume {
        dims,
        spacing,
        origin: Pt::new(0.0, 0.0, 0.0),
        direction: glam::DMat3::IDENTITY,
        voxel: VoxelKind::U16,
        data: VoxelStore::new([1, 1, 1], VoxelKind::U16),
        levels,
        present: SlicePresence::new(dims[2]),
        order: Vec::new(),
    }
}

const RIGHT: [f64; 3] = [1.0, 0.0, 0.0];
const DOWN: [f64; 3] = [0.0, 1.0, 0.0];
const FORWARD: [f64; 3] = [0.0, 0.0, 1.0];

fn view(centre: [f64; 3], axes: [[f64; 3]; 3], half: [f64; 3], mmpp: f64) -> ViewBox {
    ViewBox {
        centre: Pt::new(centre[0], centre[1], centre[2]),
        axes,
        half_extent_mm: half,
        millimetres_per_pixel: mmpp,
    }
}

/// Looking down +z at the patient origin with a box large enough to hold
/// every fixture volume. Only the pixel size matters to the level rule.
fn down_z(mmpp: f64) -> ViewBox {
    view([0.0; 3], [RIGHT, DOWN, FORWARD], [1.0e4; 3], mmpp)
}

fn keys(volume: &Volume, view: &ViewBox, level: u32) -> Result<Vec<[u32; 3]>, SelectError> {
    let mut out = Vec::new();
    volume.select_bricks(view, level, Footprint::Gradient, ID, &mut out)?;
    assert!(out.iter().all(|key| key.volume == ID && key.level == level));
    Ok(out.into_iter().map(|key| key.brick).collect())
}

// AC1. `[512, 512, 512]` at 1 mm, U16, edge 64. F-119's pyramid has
// `ceil(512 / 2^k)`: 256, 128 and 64, at 2, 4 and 8 mm, and stops at the
// one-brick level 3. Looking down z, the z edge projects to zero and the x
// and y edges project to their full spacing, so the projected voxel size of
// level k is `2^k` mm. The rule picks the largest k with `2^k <= mmpp`.
#[test]
fn level_follows_projected_millimetres_and_includes_equality() -> Result<(), SelectError> {
    let volume = geometry(
        [512, 512, 512],
        [1.0, 1.0, 1.0],
        &[[256, 256, 256], [128, 128, 128], [64, 64, 64]],
    );
    for (mmpp, expected) in [
        (0.5, 0),   // no level is at most half a millimetre, so level 0
        (1.0, 0),   // 1 <= 1, 2 > 1
        (1.999, 0), // 2 > 1.999
        (2.0, 1),   // 2 <= 2, equality admits level 1
        (3.0, 1),   // 4 > 3
        (7.999, 2), // 8 > 7.999
        (8.0, 3),   // 8 <= 8
        (9.0, 3),   // the coarsest level
    ] {
        assert_eq!(volume.select_level(&down_z(mmpp))?, expected, "mmpp {mmpp}");
    }
    Ok(())
}

// AC2. `[512, 512, 100]` at `0.5 x 0.5 x 3.0` mm. Levels by F-119:
// k1 `[256, 256, 50]` at `[1, 1, 6]`, k2 `[128, 128, 25]` at `[2, 2, 12]`,
// k3 `[64, 64, 13]` at `[4, 4, 300 / 13]`.
// Down z the z edge projects to 0, so the sizes are 0.5, 1, 2 and 4.
// Looking along x, right is z and down is y, the x edge projects to 0 and
// the sizes are the z spacings 3, 6, 12 and 23.08.
#[test]
fn level_uses_the_view_not_the_largest_spacing() -> Result<(), SelectError> {
    let volume = geometry(
        [512, 512, 100],
        [0.5, 0.5, 3.0],
        &[[256, 256, 50], [128, 128, 25], [64, 64, 13]],
    );
    let along_x = |mmpp| {
        view(
            [0.0; 3],
            [[0.0, 0.0, 1.0], DOWN, [-1.0, 0.0, 0.0]],
            [1.0e4; 3],
            mmpp,
        )
    };
    // Down z: 1 <= 1.0 picks k1. Index dims or the 3 mm spacing would not.
    assert_eq!(volume.select_level(&down_z(1.0))?, 1);
    // Down z: 4 <= 6.0 picks k3.
    assert_eq!(volume.select_level(&down_z(6.0))?, 3);
    // Along x: 3 > 1.0, nothing fits, level 0.
    assert_eq!(volume.select_level(&along_x(1.0))?, 0);
    // Along x: 6 <= 6.0 and 12 > 6.0 picks k1.
    assert_eq!(volume.select_level(&along_x(6.0))?, 1);
    // Along x: 23.08 > 23.0 picks k2, 23.08 <= 23.1 picks k3.
    assert_eq!(volume.select_level(&along_x(23.0))?, 2);
    assert_eq!(volume.select_level(&along_x(23.1))?, 3);
    Ok(())
}

// AC2, oblique. Tilting forward 60 degrees from z towards y, down becomes
// `(0, cos 60, -sin 60)`. The z edge at level 0 projects to
// `3.0 * sin 60 = 2.598`, the y edge to `0.5 * cos 60 = 0.25`, and the x
// edge to 0.5. The size is 2.598, so 2.5 mm per pixel stays at level 0 and
// 2.6 does not move to k1, whose z edge projects to `6 sin 60 = 5.196`.
#[test]
fn level_uses_direction_cosines_for_an_oblique_view() -> Result<(), SelectError> {
    let volume = geometry(
        [512, 512, 100],
        [0.5, 0.5, 3.0],
        &[[256, 256, 50], [128, 128, 25], [64, 64, 13]],
    );
    let (sin, cos) = 60.0_f64.to_radians().sin_cos();
    let tilted = |mmpp| {
        view(
            [0.0; 3],
            [RIGHT, [0.0, cos, -sin], [0.0, sin, cos]],
            [1.0e4; 3],
            mmpp,
        )
    };
    assert_eq!(volume.select_level(&tilted(2.5))?, 0);
    assert_eq!(volume.select_level(&tilted(2.6))?, 0);
    assert_eq!(volume.select_level(&tilted(5.2))?, 1);
    Ok(())
}

// AC3. `[256, 256, 64]` at 1 mm, origin 0, identity, edge 64, grid
// `[4, 4, 1]`. Brick i on x covers `[64 i - 0.5, 64 i + 63.5]` mm, so the
// faces are -0.5, 63.5, 127.5, 191.5 and 255.5.
#[test]
fn axis_aligned_keys_and_touching_faces() -> Result<(), SelectError> {
    let volume = geometry([256, 256, 64], [1.0, 1.0, 1.0], &[]);
    let axes = [RIGHT, DOWN, FORWARD];
    // x in [100, 150] meets bricks 1 and 2, y in [10, 20] meets brick 0.
    let inside = view([125.0, 15.0, 0.0], axes, [25.0, 5.0, 1.0e3], 1.0);
    assert_eq!(keys(&volume, &inside, 0)?, vec![[1, 0, 0], [2, 0, 0]]);
    // x in [127.5, 150]: brick 1's upper face is 127.5. Touching is visible.
    let touching = view([138.75, 15.0, 0.0], axes, [11.25, 5.0, 1.0e3], 1.0);
    assert_eq!(keys(&volume, &touching, 0)?, vec![[1, 0, 0], [2, 0, 0]]);
    // x in [127.75, 150]: brick 1's cells end a quarter voxel away, inside
    // its one-cell margin, F-296, because a ray in cell 128 reads cell 127
    // for its gradient.
    let beyond = view([138.875, 15.0, 0.0], axes, [11.125, 5.0, 1.0e3], 1.0);
    assert_eq!(keys(&volume, &beyond, 0)?, vec![[1, 0, 0], [2, 0, 0]]);
    // x in [128.75, 150]: 1.25 voxels past brick 1's face at 127.5, beyond
    // the margin and the guard band, `127.5 + 1 + 1 / 16 = 128.5625`.
    let past = view([139.375, 15.0, 0.0], axes, [10.625, 5.0, 1.0e3], 1.0);
    assert_eq!(keys(&volume, &past, 0)?, vec![[2, 0, 0]]);
    // x in [128.53125, 150]: brick 1's widened region ends at 128.5, 1/32
    // voxel short, inside the 1/16 voxel guard band that covers the
    // shader's f32 ray positions, so it is kept. Without the guard it is
    // not. The 128.75 row above is outside the guard band.
    let guarded = view(
        [139.265_625, 15.0, 0.0],
        axes,
        [10.734_375, 5.0, 1.0e3],
        1.0,
    );
    assert_eq!(keys(&volume, &guarded, 0)?, vec![[1, 0, 0], [2, 0, 0]]);
    // y in [63.5, 64]: touches row 0's face and enters row 1.
    let rows = view([139.375, 63.75, 0.0], axes, [10.625, 0.25, 1.0e3], 1.0);
    assert_eq!(
        keys(&volume, &rows, 0)?,
        vec![[2, 0, 0], [2, 1, 0]],
        "x fastest, then y"
    );
    // A box wholly outside the volume selects nothing.
    let outside = view([300.0, 15.0, 0.0], axes, [10.0, 5.0, 1.0e3], 1.0);
    assert_eq!(keys(&volume, &outside, 0)?, Vec::<[u32; 3]>::new());
    // Depth culls too: z in [70, 80] misses the slab `[-0.5, 63.5]`.
    let behind = view([125.0, 15.0, 75.0], axes, [25.0, 5.0, 5.0], 1.0);
    assert_eq!(keys(&volume, &behind, 0)?, Vec::<[u32; 3]>::new());
    Ok(())
}

// AC5. `[130, 64, 64]` at 1 mm. Level 1 is `[65, 32, 32]` at 2 mm with
// grid `[2, 1, 1]`. Level 1 brick 1 holds cell 64 only, `[63.5, 64.5]` in
// level 1 index, widened by one level 1 cell to `[62.5, 65.5]`. Under
// `u = (c + 0.5) * 2 - 0.5` that is `[125.5, 131.5]` mm, plus the 1/16 guard
// `[125.4375, 131.5625]`. Brick 0 is `[-1.5, 64.5]`, so `[-2.5625, 129.5625]`.
// The tempting `c * spacing_1` puts brick 1 at `[124.9375, 131.0625]`.
#[test]
fn coarse_levels_use_the_half_voxel_convention() -> Result<(), SelectError> {
    let volume = geometry([130, 64, 64], [1.0, 1.0, 1.0], &[[65, 32, 32]]);
    let axes = [RIGHT, DOWN, FORWARD];
    // x in [131.25, 140]: inside brick 1's region, past its tempting end
    // at 131.0625 and past brick 0's end at 129.5625.
    let high = view([135.625, 10.0, 10.0], axes, [4.375, 1.0, 1.0], 1.0);
    assert_eq!(keys(&volume, &high, 1)?, vec![[1, 0, 0]]);
    // x in [125.25, 125.375]: inside brick 0's region and short of brick 1's
    // start at 125.4375. The tempting mapping starts brick 1 at 124.9375.
    let low = view([125.3125, 10.0, 10.0], axes, [0.0625, 1.0, 1.0], 1.0);
    assert_eq!(keys(&volume, &low, 1)?, vec![[0, 0, 0]]);
    Ok(())
}

// AC6. Panning the AC3 box by one brick width, 64 mm, moves x from
// `[100, 150]` to `[164, 214]`: brick 1 leaves and brick 3 enters.
#[test]
fn panning_one_brick_moves_the_selection() -> Result<(), SelectError> {
    let volume = geometry([256, 256, 64], [1.0, 1.0, 1.0], &[]);
    let axes = [RIGHT, DOWN, FORWARD];
    let mut out = Vec::new();
    volume.select_bricks(
        &view([125.0, 15.0, 0.0], axes, [25.0, 5.0, 1.0e3], 1.0),
        0,
        Footprint::Gradient,
        ID,
        &mut out,
    )?;
    assert_eq!(
        out.iter().map(|key| key.brick).collect::<Vec<_>>(),
        vec![[1, 0, 0], [2, 0, 0]]
    );
    volume.select_bricks(
        &view([189.0, 15.0, 0.0], axes, [25.0, 5.0, 1.0e3], 1.0),
        0,
        Footprint::Gradient,
        ID,
        &mut out,
    )?;
    assert_eq!(
        out.iter().map(|key| key.brick).collect::<Vec<_>>(),
        vec![[2, 0, 0], [3, 0, 0]]
    );
    Ok(())
}

// AC7. Every refusal names itself and leaves `out` unchanged.
#[test]
fn refusals_leave_the_output_unchanged() {
    let volume = geometry([256, 256, 64], [1.0, 1.0, 1.0], &[]);
    let axes = [RIGHT, DOWN, FORWARD];
    let held = BrickKey {
        volume: ID,
        time: 0,
        level: 0,
        brick: [3, 3, 0],
    };
    let good = view([0.0; 3], axes, [1.0; 3], 1.0);
    let cases = [
        view([f64::NAN, 0.0, 0.0], axes, [1.0; 3], 1.0),
        view([0.0; 3], axes, [1.0, f64::INFINITY, 1.0], 1.0),
        view([0.0; 3], axes, [1.0, -0.5, 1.0], 1.0),
        view([0.0; 3], axes, [1.0; 3], 0.0),
        view([0.0; 3], axes, [1.0; 3], -1.0),
        view([0.0; 3], axes, [1.0; 3], f64::NAN),
        view([0.0; 3], [RIGHT, RIGHT, FORWARD], [1.0; 3], 1.0),
        view([0.0; 3], [[2.0, 0.0, 0.0], DOWN, FORWARD], [1.0; 3], 1.0),
    ];
    for case in cases {
        let mut out = vec![held];
        assert_eq!(volume.select_level(&case), Err(SelectError::View));
        assert_eq!(
            volume.select_bricks(&case, 0, Footprint::Gradient, ID, &mut out),
            Err(SelectError::View)
        );
        assert_eq!(out, vec![held]);
    }
    let mut out = vec![held];
    assert!(matches!(
        volume.select_bricks(&good, 1, Footprint::Gradient, ID, &mut out),
        Err(SelectError::Volume(_))
    ));
    assert_eq!(out, vec![held]);
    // A one-pixel-wide camera has a zero half extent on that axis. It is a
    // plane of rays, not a refusal.
    let flat = view([125.0, 15.0, 0.0], axes, [0.0, 5.0, 1.0e3], 1.0);
    assert_eq!(keys(&volume, &flat, 0), Ok(vec![[1, 0, 0]]));
    // One level always selects level 0.
    assert_eq!(volume.select_level(&down_z(100.0)), Ok(0));
}

// AC9. A caller that pre-sizes `out` to the level 0 grid count never sees
// it reallocate across calls.
#[test]
fn a_presized_output_is_not_reallocated() -> Result<(), SelectError> {
    let volume = geometry([256, 256, 64], [1.0, 1.0, 1.0], &[[128, 128, 32]]);
    let axes = [RIGHT, DOWN, FORWARD];
    let mut out = Vec::with_capacity(16);
    let address = out.as_ptr();
    for (centre, level) in [(125.0, 0), (60.0, 0), (125.0, 1), (0.0, 0)] {
        volume.select_bricks(
            &view([centre, 128.0, 30.0], axes, [1.0e3; 3], 1.0),
            level,
            Footprint::Gradient,
            ID,
            &mut out,
        )?;
        assert_eq!(out.as_ptr(), address);
        assert_eq!(out.capacity(), 16);
    }
    assert_eq!(out.len(), 16, "the whole grid is visible");
    Ok(())
}

/// The level 0 brick holding the cell a patient point falls in, found by
/// inverting C.7.6.2.1.1 directly: `i_k = (p - origin) . col_k / spacing_k`,
/// then the nearest voxel centre. `None` outside the volume.
fn brick_at(volume: &Volume, point: DVec3, edge: u32) -> Option<[u32; 3]> {
    let offset = point - DVec3::new(volume.origin.x, volume.origin.y, volume.origin.z);
    let direction = volume.direction;
    let columns = [direction.x_axis, direction.y_axis, direction.z_axis];
    let mut brick = [0u32; 3];
    let axes = brick
        .iter_mut()
        .zip(columns)
        .zip(volume.spacing)
        .zip(volume.dims);
    for (((slot, column), spacing), dims) in axes {
        let index = offset.dot(column) / spacing;
        let limit = f64::from(dims) - 0.5;
        if !(-0.5..limit).contains(&index) {
            return None;
        }
        let cell = (index + 0.5).floor();
        let target = (cell / f64::from(edge)).floor();
        // The brick column lies in `0..=dims / edge`, a handful of values.
        // Each candidate is a whole number, so the nearest is the match.
        *slot = (0..=dims / edge).min_by(|a, b| {
            (f64::from(*a) - target)
                .abs()
                .total_cmp(&(f64::from(*b) - target).abs())
        })?;
    }
    Some(brick)
}

// AC4. An oblique volume: direction columns rotated 30 degrees about z with
// a negative row x cosine, spacing `0.8 x 0.8 x 2.5`, origin away from 0.
// The view orbits 35 degrees azimuth and 20 elevation. The independent
// oracle samples the view box on a lattice and inverts each point to its
// brick. Every brick the oracle hits must be selected. Every selected brick
// must have a lattice point within one lattice step of the view box, which
// an index-space box test or a dropped negative cosine does not satisfy.
#[test]
fn oblique_selection_never_drops_a_brick_the_box_reaches() -> Result<(), SelectError> {
    let (s, c) = 30.0_f64.to_radians().sin_cos();
    let mut volume = geometry([200, 200, 60], [0.8, 0.8, 2.5], &[]);
    volume.origin = Pt::new(-40.0, 25.0, -10.0);
    volume.direction = glam::DMat3::from_cols(
        glam::DVec3::new(-c, -s, 0.0),
        glam::DVec3::new(s, -c, 0.0),
        glam::DVec3::new(0.0, 0.0, 1.0),
    );
    let (sa, ca) = 35.0_f64.to_radians().sin_cos();
    let (se, ce) = 20.0_f64.to_radians().sin_cos();
    let right = DVec3::new(ca, 0.0, -sa);
    let down = DVec3::new(-sa * se, ce, -ca * se);
    let forward = DVec3::new(sa * ce, se, ca * ce);
    let centre = volume.voxel_world([90.0, 120.0, 30.0]);
    let middle = DVec3::new(centre.x, centre.y, centre.z);
    let [half_right, half_down, half_forward] = [30.0, 18.0, 400.0];
    let window = view(
        middle.to_array(),
        [right.to_array(), down.to_array(), forward.to_array()],
        [half_right, half_down, half_forward],
        1.0,
    );
    let selected = keys(&volume, &window, 0)?;

    // Lattice parameter `n` of `total` steps maps to `(2 n / total - 1) h`.
    let along = |n: u32, total: u32, h: f64| (2.0 * f64::from(n) / f64::from(total) - 1.0) * h;
    let mut reached = std::collections::BTreeSet::new();
    let mut lattice = Vec::new();
    for i in 0..=30 {
        for j in 0..=18 {
            for k in 0..=200 {
                let point = middle
                    + right * along(i, 30, half_right)
                    + down * along(j, 18, half_down)
                    + forward * along(k, 200, half_forward);
                lattice.push(point);
                if let Some(brick) = brick_at(&volume, point, 64) {
                    reached.insert(brick);
                }
            }
        }
    }
    let chosen: std::collections::BTreeSet<_> = selected.iter().copied().collect();
    assert!(!reached.is_empty());
    assert!(
        reached.is_subset(&chosen),
        "reached {reached:?} selected {chosen:?}"
    );
    // Each selected brick holds a lattice point, or a point one lattice step
    // away on each axis: 2 mm along right and down, 4 mm along forward.
    let reach = [-1.0, 0.0, 1.0];
    for brick in &selected {
        let near = lattice.iter().any(|&point| {
            reach.iter().any(|&a| {
                reach.iter().any(|&b| {
                    reach.iter().any(|&f| {
                        let moved =
                            point + right * (2.0 * a) + down * (2.0 * b) + forward * (4.0 * f);
                        brick_at(&volume, moved, 64) == Some(*brick)
                    })
                })
            })
        });
        assert!(
            near,
            "brick {brick:?} is selected but no ray point reaches it"
        );
    }
    Ok(())
}

// AC4, worked by hand. The same rotated basis, 0.8 mm in plane, origin
// `O = (-40, 25, -10)`, looking down z with a box of half width 2 mm.
// The box centre is voxel `(70, 10, 30)`. A box corner moves the row index
// by `(-cos 30 dx - sin 30 dy) / 0.8` and the column index by
// `(sin 30 dx - cos 30 dy) / 0.8`, at most `(0.866 + 0.5) * 2 / 0.8 = 3.415`
// voxels either way. So the box spans row index `[66.585, 73.415]` and
// column index `[6.585, 13.415]`: strictly inside brick column 1 (63.5 to
// 127.5) and brick row 0. Brick `[0, 0, 0]` is separated along the volume's
// own row axis by 3.085 voxels. The box centre in patient millimetres is
// `O + 0.8 * (70 * col0 + 10 * col1) = (-84.5, -9.9, 65)`, so reading
// patient millimetres as indices puts it outside the volume and selects
// nothing. Dropping the negative cosine mirrors the row index to -70, also
// outside the volume.
#[test]
fn oblique_volume_keys_worked_by_hand() -> Result<(), SelectError> {
    let (s, c) = 30.0_f64.to_radians().sin_cos();
    let mut volume = geometry([200, 200, 60], [0.8, 0.8, 2.5], &[]);
    volume.origin = Pt::new(-40.0, 25.0, -10.0);
    volume.direction = glam::DMat3::from_cols(
        glam::DVec3::new(-c, -s, 0.0),
        glam::DVec3::new(s, -c, 0.0),
        glam::DVec3::new(0.0, 0.0, 1.0),
    );
    let centre = volume.voxel_world([70.0, 10.0, 30.0]);
    let window = view(
        [centre.x, centre.y, centre.z],
        [RIGHT, DOWN, FORWARD],
        [2.0, 2.0, 1.0],
        1.0,
    );
    assert_eq!(keys(&volume, &window, 0)?, vec![[1, 0, 0]]);
    Ok(())
}

/// Oblique unit axes with no zero component: `u = (1, -1, 1) / sqrt 3`,
/// `p = (1, 1, 0) / sqrt 2`, `q = u x p = (-1, 1, 2) / sqrt 6`, and
/// `v = (p + q) / sqrt 2`, `w = (q - p) / sqrt 2`. Orthonormal by
/// construction.
fn oblique_axes() -> [DVec3; 3] {
    let u = DVec3::new(1.0, -1.0, 1.0) / 3.0_f64.sqrt();
    let p = DVec3::new(1.0, 1.0, 0.0) / 2.0_f64.sqrt();
    let q = DVec3::new(-1.0, 1.0, 2.0) / 6.0_f64.sqrt();
    let v = (p + q) / 2.0_f64.sqrt();
    let w = (q - p) / 2.0_f64.sqrt();
    [v, w, u]
}

// S1, pass 1. A rod along `u` beside brick `[0, 0, 0]`'s outer z edge at
// `x = y = -0.5`, centred at `(-0.5, -0.5, 30) - d (1, 1, 0) / sqrt 2`
// with half extents `[0.2, 0.2, 20]`. By vertex enumeration over the
// guarded brick, independent of the selector, only the cross axis
// `z x u` separates at `d = 2.0` and nothing separates at `d = 1.2`, with
// the brick widened by one cell and the guard band, F-296.
#[test]
fn an_edge_edge_gap_needs_a_cross_axis() -> Result<(), SelectError> {
    let volume = geometry([128, 128, 64], [1.0, 1.0, 1.0], &[]);
    let [v, w, u] = oblique_axes();
    let diagonal = DVec3::new(1.0, 1.0, 0.0) / 2.0_f64.sqrt();
    let rod = |d: f64| {
        let centre = DVec3::new(-0.5, -0.5, 30.0) - diagonal * d;
        view(
            centre.to_array(),
            [v.to_array(), w.to_array(), u.to_array()],
            [0.2, 0.2, 20.0],
            1.0,
        )
    };
    assert_eq!(keys(&volume, &rod(1.2), 0)?, vec![[0, 0, 0]]);
    assert_eq!(keys(&volume, &rod(2.0), 0)?, Vec::<[u32; 3]>::new());
    Ok(())
}

// S1, pass 1. A thin oblique box, half extents `[0.2, 5, 5]` along
// `[v, w, u]`, centred half a millimetre along `v` from brick `[0, 0, 0]`'s
// outer corner widened by one cell and the guard band,
// `(64.5625, 64.5625, 64.5625)`. Every component of
// `v` is positive, so that corner is the brick's farthest point along `v`,
// and the gap along `v` is `0.5 - 0.2 = 0.3` mm. Vertex enumeration finds
// `v` the only separating axis for that brick and none for the other seven.
#[test]
fn an_oblique_view_face_alone_can_separate() -> Result<(), SelectError> {
    let volume = geometry([128, 128, 128], [1.0, 1.0, 1.0], &[]);
    let [v, w, u] = oblique_axes();
    let corner = DVec3::splat(63.5 + 1.0 + 1.0 / 16.0);
    let centre = corner + v * 0.5;
    let window = view(
        centre.to_array(),
        [v.to_array(), w.to_array(), u.to_array()],
        [0.2, 5.0, 5.0],
        1.0,
    );
    assert_eq!(
        keys(&volume, &window, 0)?,
        vec![
            [1, 0, 0],
            [0, 1, 0],
            [1, 1, 0],
            [0, 0, 1],
            [1, 0, 1],
            [0, 1, 1],
            [1, 1, 1]
        ]
    );
    Ok(())
}

// N1, pass 1. A `[512, 1, 1]` volume keeps y and z at one voxel on every
// level, so looking along x every level's projected voxel is 1 mm. All
// four tie at 1 <= 5, and the documented rule takes the lower index.
#[test]
fn a_projected_size_tie_takes_the_lower_level() -> Result<(), SelectError> {
    let volume = geometry(
        [512, 1, 1],
        [1.0, 1.0, 1.0],
        &[[256, 1, 1], [128, 1, 1], [64, 1, 1]],
    );
    let along_x = view(
        [0.0; 3],
        [[0.0, 0.0, 1.0], DOWN, [-1.0, 0.0, 0.0]],
        [1.0e4; 3],
        5.0,
    );
    assert_eq!(volume.select_level(&along_x)?, 0);
    Ok(())
}

// S1, pass 1. The mirror of the oblique view: a `[128, 64, 64]` volume
// whose direction columns are `[v, w, u]`, determinant 1, and an
// axis-aligned cube of half width 0.2 mm at voxel `(65.0625, 30, 30)`, half
// a millimetre beyond brick `[0, 0, 0]`'s widened face at index 64.5625.
// The cube reaches `0.2 * (v_x + v_y + v_z) = 0.315` mm along `v`, so the
// gap is 0.185 mm. Vertex enumeration finds `v` the only separating axis.
#[test]
fn an_oblique_brick_face_alone_can_separate() -> Result<(), SelectError> {
    let [v, w, u] = oblique_axes();
    let mut volume = geometry([128, 64, 64], [1.0, 1.0, 1.0], &[]);
    volume.direction = glam::DMat3::from_cols(v, w, u);
    let centre = volume.voxel_world([63.5 + 1.0 + 1.0 / 16.0 + 0.5, 30.0, 30.0]);
    let window = view(
        [centre.x, centre.y, centre.z],
        [RIGHT, DOWN, FORWARD],
        [0.2; 3],
        1.0,
    );
    assert_eq!(keys(&volume, &window, 0)?, vec![[1, 0, 0]]);
    Ok(())
}

// F-296 review pass 2 D1. At diffuse 0 no neighbour can change a pixel, so
// an unlit view spends no slot on the margin. The AC3 box x in [127.75, 150] reaches brick 1 only
// through its one-cell margin, so `Cells` keeps brick 2 alone.
#[test]
fn an_unlit_footprint_spends_no_slot_on_the_margin() -> Result<(), SelectError> {
    let volume = geometry([256, 256, 64], [1.0, 1.0, 1.0], &[]);
    let beyond = view(
        [138.875, 15.0, 0.0],
        [RIGHT, DOWN, FORWARD],
        [11.125, 5.0, 1.0e3],
        1.0,
    );
    let mut cells = Vec::new();
    volume.select_bricks(&beyond, 0, Footprint::Cells, ID, &mut cells)?;
    assert_eq!(
        cells.iter().map(|key| key.brick).collect::<Vec<_>>(),
        vec![[2, 0, 0]]
    );
    let mut lit = Vec::new();
    volume.select_bricks(&beyond, 0, Footprint::Gradient, ID, &mut lit)?;
    assert_eq!(
        lit.iter().map(|key| key.brick).collect::<Vec<_>>(),
        vec![[1, 0, 0], [2, 0, 0]]
    );
    Ok(())
}
