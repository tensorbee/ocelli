// Volume composite ray. Appended to voi.wgsl and table_index.
// Every ready brick is packed into one 3D atlas per sample format. A brick
// coordinate maps through a 3D indirection texture to an atlas cell, and the
// cell's texel origin plus the local voxel is the atlas sample. A zero
// indirection entry is an absent brick. A fixed-axis step consults the
// residency texture before any brick is read. A camera ray walks positive
// length chords.
// The residency texture and the indirection texture are the last two bindings
// in group 1. The voi.wgsl reservations put the route uniform at group 0
// binding 1 and the folded modality table at binding 2, so this file's
// uniforms start at binding 3. Opacity is a 256-entry uniform at group 0
// binding 4. The address is table_index of the display value with last 255.
// Entries are packed as vec4 so the uniform stride is 16. Shade weights are a
// 16-byte uniform at group 0 binding 5. The default the host writes is ambient
// 1 and diffuse 0. The normal is the central difference of modality values,
// as the reference renderer's is, F-297. A neighbour a clip plane removes
// reads 0, a neighbour in another bound brick is read there, an index past a
// face clamps to the face, and a neighbour in an unbound brick reads the
// centre's value, F-296.
// The light for a camera ray points toward the camera in the physical
// volume basis. Shade is ambient when the gradient length is 0, otherwise
// ambient + diffuse * abs(dot(n, light)), two-sided, F-297. The shaded value is
// colour * shade. Transfer opacity is not multiplied by the shade.
// Clip planes are a 256-byte uniform at group 0 binding 6. The patient
// point uses the volume origin, spacing and direction. A sample is kept
// when dot(point - plane_origin, normal) >= 0, which includes the plane.
// A disabled slot has normal.w of 0. A discarded sample adds nothing.
// Colour at group 0 binding 8 is continuous grayscale or RGB Stops. The
// preset uses the same post-VOI table index as the independent opacity.
// F-122 adds the camera-forward depth band: two patient-millimetre bounds on
// the ray parameter that clip the same interval the host uses for brick
// selection. A full-volume view writes the whole traversal.
// No storage buffer and no compute.

struct RayParams {
    axis : u32,
    from_far : u32,
    dim_x : u32,
    dim_y : u32,
    dim_z : u32,
    steps : u32,
    kind : u32,
    edge : u32,
    atlas_cells_x : u32,
    atlas_cells_y : u32,
    ind_x : u32,
    ind_y : u32,
    ind_z : u32,
    pad0 : u32,
    pad1 : u32,
    pad2 : u32,
    spacing_x : f32,
    spacing_y : f32,
    spacing_z : f32,
    // F-121. The level-zero minimum spacing, HLD 30.1's ds_ref. A coarse
    // level's longer segment is corrected against this, never against its
    // own spacing.
    opacity_reference_step_mm : f32,
    // F-122. The camera-forward band on the ray parameter, in patient
    // millimetres. A full-volume view is the whole traversal.
    depth_near_mm : f32,
    depth_far_mm : f32,
    pad3 : f32,
    pad4 : f32,
}

@group(0) @binding(3) var<uniform> ray : RayParams;

struct OpacitySamples {
    values : array<vec4<f32>, 64>,
}

@group(0) @binding(4) var<uniform> opacity : OpacitySamples;

struct ShadeParams {
    ambient : f32,
    diffuse : f32,
    pad0 : f32,
    pad1 : f32,
}

@group(0) @binding(5) var<uniform> shade : ShadeParams;

struct CropSlot {
    origin : vec4<f32>,
    normal : vec4<f32>,
}

struct CropParams {
    origin : vec4<f32>,
    axis_x : vec4<f32>,
    axis_y : vec4<f32>,
    axis_z : vec4<f32>,
    planes : array<CropSlot, 6>,
}

@group(0) @binding(6) var<uniform> crop : CropParams;

struct RayCamera {
    first : vec4<f32>,
    column : vec4<f32>,
    row : vec4<f32>,
    forward : vec4<f32>,
    light : vec4<f32>,
    // Width, height, traversal bound, enabled.
    extent : vec4<u32>,
}

@group(0) @binding(7) var<uniform> camera : RayCamera;

struct RayColour {
    mode : vec4<u32>,
    rgba : array<vec4<u32>, 64>,
}

@group(0) @binding(8) var<uniform> ray_colour : RayColour;

@group(1) @binding(0) var atlas_tex : texture_3d<__ATLAS_ELEMENT__>;
@group(1) @binding(1) var indirection_tex : texture_3d<u32>;
@group(1) @binding(2) var resident_tex : texture_2d<u32>;

fn sample_colour(display : f32, index : i32) -> vec3<f32> {
    if (ray_colour.mode.x == 0u) {
        return vec3<f32>(unorm8_window(display, voi.ymin, voi.ymax));
    }
    let lane = u32(clamp(index, 0, 255));
    let words = ray_colour.rgba[lane / 4u];
    let component = lane % 4u;
    var rgba = words.w;
    if (component == 0u) { rgba = words.x; }
    if (component == 1u) { rgba = words.y; }
    if (component == 2u) { rgba = words.z; }
    return vec3<f32>(
        unorm8_byte(f32(rgba & 255u)),
        unorm8_byte(f32((rgba >> 8u) & 255u)),
        unorm8_byte(f32((rgba >> 16u) & 255u)),
    );
}

fn opacity_of(index : i32) -> f32 {
    var lane = 0u;
    if (index > 0) {
        lane = u32(index);
    }
    if (lane > 255u) {
        lane = 255u;
    }
    let packed = opacity.values[lane / 4u];
    let component = lane % 4u;
    if (component == 0u) {
        return packed.x;
    }
    if (component == 1u) {
        return packed.y;
    }
    if (component == 2u) {
        return packed.z;
    }
    return packed.w;
}

@vertex
fn vs_main(@builtin(vertex_index) index : u32) -> @builtin(position) vec4<f32> {
    let u = f32((index << 1u) & 2u);
    let v = f32(index & 2u);
    return vec4<f32>(u * 2.0 - 1.0, v * 2.0 - 1.0, 0.0, 1.0);
}

fn inside_image(px : u32, py : u32) -> bool {
    if (ray.axis == 0u) {
        return px < ray.dim_y && py < ray.dim_z;
    }
    if (ray.axis == 1u) {
        return px < ray.dim_x && py < ray.dim_z;
    }
    return px < ray.dim_x && py < ray.dim_y;
}

fn voxel_of(px : u32, py : u32, step : u32) -> vec3<i32> {
    // 0 walks x. 1 walks y. 2 walks z. The pixel axes are the other two.
    if (ray.axis == 0u) {
        return vec3<i32>(i32(step), i32(px), i32(py));
    }
    if (ray.axis == 1u) {
        return vec3<i32>(i32(px), i32(step), i32(py));
    }
    return vec3<i32>(i32(px), i32(py), i32(step));
}

// F-122. The atlas cell of a brick coordinate, zero when absent.
fn brick_cell(coord : vec3<u32>) -> u32 {
    if (any(coord >= vec3<u32>(ray.ind_x, ray.ind_y, ray.ind_z))) {
        return 0u;
    }
    return textureLoad(indirection_tex, vec3<i32>(coord), 0).r;
}

// F-122. A stored sample at `local` inside atlas cell `cell`.
fn atlas_sample(cell : u32, local : vec3<u32>) -> f32 {
    if (cell == 0u || ray.atlas_cells_x == 0u || ray.atlas_cells_y == 0u) {
        return 0.0;
    }
    let index = cell - 1u;
    let x = index % ray.atlas_cells_x;
    let y = (index / ray.atlas_cells_x) % ray.atlas_cells_y;
    let z = index / (ray.atlas_cells_x * ray.atlas_cells_y);
    let origin = vec3<u32>(x, y, z) * vec3<u32>(ray.edge);
    return f32(textureLoad(atlas_tex, vec3<i32>(origin + local), 0).r);
}

// F-296 and F-297. A neighbour's modality value for the shading gradient,
// the reference renderer's rule: vtk.js takes the gradient from one 3D
// texture of modality values whose wrap modes are CLAMP_TO_EDGE, and with
// any clip plane reads 0 for a neighbour the plane removes. The clip test
// uses the neighbour's own patient point before clamping, as vtk.js tests
// the offset position. An index past a volume face clamps to the face. A
// neighbour in another bound brick is read there. A neighbour whose brick is
// not bound reads the centre's modality value. With diffuse above 0 that
// happens only while the progressive prefix is incomplete. At diffuse 0 the
// binding leaves margin bricks out and the neighbour cannot change the
// shade. The atlas cell is read even when that step's residency flag is 0,
// because the flag skips the integral and does not erase stored samples.
fn neighbour_modality(
    voxel : vec3<i32>,
    home_cell : u32,
    home : vec3<u32>,
    centre : f32,
) -> f32 {
    if (!sample_kept(patient_point(voxel))) {
        return 0.0;
    }
    if (ray.edge == 0u) {
        return centre;
    }
    let upper = vec3<i32>(i32(ray.dim_x), i32(ray.dim_y), i32(ray.dim_z)) - vec3<i32>(1);
    let index = vec3<u32>(clamp(voxel, vec3<i32>(0), upper));
    let brick = index / vec3<u32>(ray.edge);
    let local = index % vec3<u32>(ray.edge);
    if (brick.x == home.x && brick.y == home.y && brick.z == home.z) {
        return modality_stage_one(atlas_sample(home_cell, local));
    }
    let other = brick_cell(brick);
    if (other == 0u) {
        return centre;
    }
    return modality_stage_one(atlas_sample(other, local));
}

fn modality_difference(
    voxel : vec3<i32>,
    axis : vec3<i32>,
    home_cell : u32,
    home : vec3<u32>,
    centre : f32,
    spacing : f32,
) -> f32 {
    if (!(spacing > 0.0)) {
        return 0.0;
    }
    let plus = neighbour_modality(voxel + axis, home_cell, home, centre);
    let minus = neighbour_modality(voxel - axis, home_cell, home, centre);
    return (plus - minus) / (2.0 * spacing);
}

fn light_toward_near() -> vec3<f32> {
    if (ray.axis == 0u) {
        return vec3<f32>(-1.0, 0.0, 0.0);
    }
    if (ray.axis == 1u) {
        return vec3<f32>(0.0, -1.0, 0.0);
    }
    return vec3<f32>(0.0, 0.0, -1.0);
}

fn shade_of(gradient : vec3<f32>, light : vec3<f32>) -> f32 {
    let ambient = shade.ambient;
    let diffuse = shade.diffuse;
    let gradient_len = length(gradient);
    if (gradient_len == 0.0) {
        return ambient;
    }
    let n = gradient / gradient_len;
    // F-297. Two-sided, as the reference renderer lights a single-component
    // volume: vtk.js applySurfaceShadowLighting negates a negative n . L when
    // twoSidedLighting is on, its Renderer default, and cornerstone3D never
    // turns it off.
    let facing = abs(dot(n, light));
    return ambient + diffuse * facing;
}

fn patient_at(index : vec3<f32>) -> vec3<f32> {
    return crop.origin.xyz
        + crop.axis_x.xyz * (ray.spacing_x * index.x)
        + crop.axis_y.xyz * (ray.spacing_y * index.y)
        + crop.axis_z.xyz * (ray.spacing_z * index.z);
}

fn patient_point(voxel : vec3<i32>) -> vec3<f32> {
    return patient_at(vec3<f32>(voxel));
}

fn sample_kept(point : vec3<f32>) -> bool {
    for (var i = 0u; i < 6u; i = i + 1u) {
        let normal = crop.planes[i].normal;
        if (normal.w == 0.0) {
            continue;
        }
        let delta = point - crop.planes[i].origin.xyz;
        if (!(dot(delta, normal.xyz) >= 0.0)) {
            return false;
        }
    }
    return true;
}

// Return light and opacity for a complete voxel in a ready
// brick. A missing brick contributes no opacity. `require_kept` is the
// fixed-axis centre test: a step whose centre is clipped adds nothing. A
// camera ray clips its whole span once and passes a positive kept length,
// so a voxel the plane only partly covers still contributes that part.
fn voxel_sample(
    voxel : vec3<i32>,
    light : vec3<f32>,
    length_in_min_spacing : f32,
    require_kept : bool,
) -> vec4<f32> {
    if (require_kept && !sample_kept(patient_point(voxel))) {
        return vec4<f32>(0.0);
    }
    let index = vec3<u32>(voxel);
    let home = index / vec3<u32>(ray.edge);
    let cell = brick_cell(home);
    if (cell == 0u) {
        return vec4<f32>(0.0);
    }
    let local = index % vec3<u32>(ray.edge);
    // lut_chain is voi_stages(modality_stage_one(stored)). The modality
    // value is kept for the gradient, F-297.
    let modality = modality_stage_one(atlas_sample(cell, local));
    let display = voi_stages(modality);
    let display_index = table_index(display, 255u);
    let colour = sample_colour(display, display_index);
    let gx = modality_difference(voxel, vec3<i32>(1, 0, 0), cell, home, modality, ray.spacing_x);
    let gy = modality_difference(voxel, vec3<i32>(0, 1, 0), cell, home, modality, ray.spacing_y);
    let gz = modality_difference(voxel, vec3<i32>(0, 0, 1), cell, home, modality, ray.spacing_z);
    let lit = colour * shade_of(vec3<f32>(gx, gy, gz), light);
    var alpha = opacity_of(display_index);
    if (length_in_min_spacing != 1.0 && alpha > 0.0 && alpha < 1.0) {
        let transmission = 1.0 - alpha;
        // A half chord uses the square root directly. The general GPU power
        // can move its result by an ULP before subtraction amplifies it.
        if (length_in_min_spacing == 0.5) {
            alpha = 1.0 - sqrt(transmission);
        } else {
            alpha = 1.0 - pow(transmission, length_in_min_spacing);
        }
    }
    return vec4<f32>(lit, alpha);
}

fn composite(accum : vec4<f32>, sample : vec4<f32>) -> vec4<f32> {
    let remaining = 1.0 - accum.a;
    return accum + vec4<f32>(remaining * sample.rgb * sample.a, remaining * sample.a);
}

fn fixed_ray(px : u32, py : u32) -> vec4<f32> {
    if (!inside_image(px, py)) {
        return vec4<f32>(0.0);
    }
    var result = vec4<f32>(0.0);
    let n = ray.steps;
    for (var i = 0u; i < n; i = i + 1u) {
        let step = select(i, n - 1u - i, ray.from_far != 0u);
        let flag = textureLoad(resident_tex, vec2<i32>(i32(step), 0), 0).r;
        if (flag == 0u) {
            continue;
        }
        let voxel = voxel_of(px, py, step);
        result = composite(result, voxel_sample(voxel, light_toward_near(), 1.0, true));
    }
    return result;
}

// F-121. The part of the whole ray the clip planes keep, in ray
// millimetres. The kept half-space is `dot(point - origin, normal) >= 0`,
// and the patient point is linear in the ray parameter, so each active
// plane contributes one linear bound and the intersection is one interval.
// A zero-width result clips the whole ray. An axis-aligned face through a
// voxel shortens that voxel's segment, which the level-zero reference then
// corrects.
fn clipped_ray(start : vec3<f32>, velocity : vec3<f32>, entry : f32, exit : f32) -> vec2<f32> {
    let base = patient_at(start + entry * velocity);
    let rate = crop.axis_x.xyz * (ray.spacing_x * velocity.x)
        + crop.axis_y.xyz * (ray.spacing_y * velocity.y)
        + crop.axis_z.xyz * (ray.spacing_z * velocity.z);
    var low = entry;
    var high = exit;
    for (var i = 0u; i < 6u; i = i + 1u) {
        let normal = crop.planes[i].normal;
        if (normal.w == 0.0) {
            continue;
        }
        let offset = dot(base - crop.planes[i].origin.xyz, normal.xyz);
        let slope = dot(rate, normal.xyz);
        if (slope == 0.0) {
            if (offset < 0.0) {
                return vec2<f32>(entry, entry);
            }
        } else {
            // offset + slope * (t - entry) >= 0.
            let crossing = entry - offset / slope;
            if (slope > 0.0) {
                low = max(low, crossing);
            } else {
                high = min(high, crossing);
            }
        }
    }
    if (high <= low) {
        return vec2<f32>(entry, entry);
    }
    return vec2<f32>(low, high);
}

fn camera_ray(pixel : vec2<u32>) -> vec4<f32> {
    if (any(pixel >= camera.extent.xy)) {
        return vec4<f32>(0.0);
    }
    let dims = vec3<i32>(i32(ray.dim_x), i32(ray.dim_y), i32(ray.dim_z));
    let upper = vec3<f32>(dims) - vec3<f32>(0.5);
    let start = camera.first.xyz + f32(pixel.x) * camera.column.xyz + f32(pixel.y) * camera.row.xyz;
    let velocity = camera.forward.xyz;
    // The fitted volume lies within a diameter of the initial ray plane.
    var entry = 0.0;
    var exit = camera.first.w;
    for (var axis = 0u; axis < 3u; axis += 1u) {
        if (velocity[axis] == 0.0) {
            if (start[axis] < -0.5 || start[axis] > upper[axis]) {
                return vec4<f32>(0.0);
            }
        } else {
            let below = (-0.5 - start[axis]) / velocity[axis];
            let above = (upper[axis] - start[axis]) / velocity[axis];
            entry = max(entry, min(below, above));
            exit = min(exit, max(below, above));
        }
    }
    if (!(entry < exit)) {
        return vec4<f32>(0.0);
    }
    let clipped = clipped_ray(start, velocity, entry, exit);
    // F-122. The camera-forward depth band clips the same interval the host
    // used to select bricks. A full-volume view writes the whole traversal.
    let band_low = max(clipped.x, ray.depth_near_mm);
    let band_high = min(clipped.y, ray.depth_far_mm);
    if (!(band_low < band_high)) {
        return vec4<f32>(0.0);
    }
    let delta = vec3<i32>(sign(velocity));
    let shifted = start + entry * velocity + vec3<f32>(0.5);
    // An exact boundary starts in the voxel entered in the walk direction.
    let first = select(floor(shifted), ceil(shifted) - vec3<f32>(1.0), delta < vec3<i32>(0));
    var voxel = clamp(vec3<i32>(first), vec3<i32>(0), dims - vec3<i32>(1));
    let reference = ray.opacity_reference_step_mm;
    let half_step = 0.5 * vec3<f32>(delta);
    var result = vec4<f32>(0.0);
    for (var i = 0u; i < camera.extent.z; i += 1u) {
        if (any(voxel < vec3<i32>(0)) || any(voxel >= dims)) {
            break;
        }
        let next_planes = vec3<f32>(voxel) + half_step;
        var crossing = vec3<f32>(exit);
        for (var axis = 0u; axis < 3u; axis += 1u) {
            if (delta[axis] != 0) {
                crossing[axis] = (next_planes[axis] - start[axis]) / velocity[axis];
            }
        }
        let next = min(exit, min(crossing.x, min(crossing.y, crossing.z)));
        if (next > entry) {
            let low = max(entry, band_low);
            let high = min(next, band_high);
            // A zero-width span adds nothing, including at full opacity.
            if (high > low) {
                let sample = voxel_sample(
                    voxel,
                    camera.light.xyz,
                    (high - low) / reference,
                    false,
                );
                result = composite(result, sample);
            }
        }
        if (next >= exit) {
            break;
        }
        // Advance all tied planes, so corner- and edge-only voxels add zero.
        // Scalar branches keep integer vector mix out of the WebGL2 shader.
        if (crossing.x <= next) { voxel.x += delta.x; }
        if (crossing.y <= next) { voxel.y += delta.y; }
        if (crossing.z <= next) { voxel.z += delta.z; }
        entry = max(entry, next);
    }
    return result;
}

@fragment
fn fs_main(@builtin(position) at : vec4<f32>) -> @location(0) vec4<f32> {
    if (ray.edge == 0u) {
        return vec4<f32>(0.0);
    }
    let pixel = vec2<u32>(at.xy);
    // F-315. On an 8-bit unorm target `sample_colour` carries display codes,
    // the premultiplied composite is linear in them, and the store rounds the
    // colour and the unit alpha half up.
    var traced = vec4<f32>(0.0);
    if (camera.extent.w == 0u) {
        traced = fixed_ray(pixel.x, pixel.y);
    } else {
        traced = camera_ray(pixel);
    }
    return unorm8_store(traced.rgb, traced.a);
}
