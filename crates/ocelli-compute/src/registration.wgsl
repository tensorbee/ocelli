struct Params {
    fixed: vec4<u32>,
    moving: vec4<u32>,
    start: vec4<u32>,
    extent: vec4<u32>,
    fixed_axes: array<vec4<f32>, 3>,
    candidates: array<vec4<f32>, 27>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> fixed_samples: array<u32>;
@group(0) @binding(2) var<storage, read> moving_samples: array<u32>;
@group(0) @binding(3) var<storage, read_write> scores: array<u32>;
override lanes: u32;

const INVALID: u32 = 0x7f800000u;
// IEEE f32 bits of 2^55. For at most 4096 samples this leaves headroom
// for interpolation, subtraction, squaring, and accumulation in f32.
const MAX_ABS_SAMPLE: u32 = 0x5b000000u;
const ABS_BITS: u32 = 0x7fffffffu;

fn linear_index(point: vec3<u32>, dims: vec3<u32>) -> u32 {
    return point.x + dims.x * (point.y + dims.y * point.z);
}

fn moving_at(x: u32, y: u32, z: u32) -> u32 {
    return moving_samples[linear_index(vec3(x, y, z), params.moving.xyz)];
}

struct MovingSample {
    value: f32,
    valid: bool,
}

// At an integral coordinate, both ends of that interpolation axis use that
// center. Test the bit patterns before float arithmetic under WGSL §15.7.2.
fn moving_value(point: vec3<f32>) -> MovingSample {
    let lo = vec3<u32>(floor(point));
    let hi = vec3<u32>(ceil(point));
    let fraction = point - vec3<f32>(lo);
    let front_bits = vec4(
        moving_at(lo.x, lo.y, lo.z), moving_at(hi.x, lo.y, lo.z),
        moving_at(lo.x, hi.y, lo.z), moving_at(hi.x, hi.y, lo.z),
    );
    let back_bits = vec4(
        moving_at(lo.x, lo.y, hi.z), moving_at(hi.x, lo.y, hi.z),
        moving_at(lo.x, hi.y, hi.z), moving_at(hi.x, hi.y, hi.z),
    );
    if any((front_bits & vec4(ABS_BITS)) > vec4(MAX_ABS_SAMPLE))
        || any((back_bits & vec4(ABS_BITS)) > vec4(MAX_ABS_SAMPLE)) {
        return MovingSample(0.0, false);
    }
    let front = bitcast<vec4<f32>>(front_bits);
    let back = bitcast<vec4<f32>>(back_bits);
    let front_row = mix(mix(front.x, front.y, fraction.x), mix(front.z, front.w, fraction.x), fraction.y);
    let back_row = mix(mix(back.x, back.y, fraction.x), mix(back.z, back.w, fraction.x), fraction.y);
    return MovingSample(mix(front_row, back_row, fraction.z), true);
}

@compute @workgroup_size(lanes)
fn score_candidates(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= 27u { return; }
    let candidate = params.candidates[id.x];
    if candidate.w == 0.0 {
        scores[id.x] = INVALID;
        return;
    }
    let last = vec3<f32>(params.moving.xyz - 1u);
    var sum = 0.0;
    for (var index = 0u; index < params.fixed.w; index += 1u) {
        let row = index / params.extent.x;
        let local = vec3(index % params.extent.x, row % params.extent.y, row / params.extent.y);
        let voxel = params.start.xyz + local;
        let p = candidate.xyz + f32(local.x) * params.fixed_axes[0].xyz
            + f32(local.y) * params.fixed_axes[1].xyz + f32(local.z) * params.fixed_axes[2].xyz;
        // The CPU already admitted the whole box in f64. Clamp to its known
        // support here to absorb rounding at a boundary in the f32 evaluation.
        let moving = moving_value(clamp(p, vec3(0.0), last));
        let fixed = fixed_samples[linear_index(voxel, params.fixed.xyz)];
        if !moving.valid || (fixed & ABS_BITS) > MAX_ABS_SAMPLE {
            scores[id.x] = INVALID;
            return;
        }
        let difference = bitcast<f32>(fixed) - moving.value;
        sum += difference * difference;
    }
    scores[id.x] = bitcast<u32>(sum);
}
