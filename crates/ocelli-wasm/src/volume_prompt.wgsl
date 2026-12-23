// One texture array layer per requested acquired slice. For a single-slice
// request the first score slice is the seed and the destination has one layer.
struct MaskParams {
    width: u32,
    height: u32,
    first_slice: u32,
    layers: u32,
}

@group(0) @binding(0) var<storage, read> scores: array<u32>;
@group(0) @binding(1) var mask: texture_storage_2d_array<rgba8unorm, write>;
@group(0) @binding(2) var<uniform> params: MaskParams;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= params.width || id.y >= params.height || id.z >= params.layers {
        return;
    }
    let source_z = params.first_slice + id.z;
    let offset = (source_z * params.height + id.y) * params.width + id.x;
    // Classify the float32 storage bits so positive subnormals survive GPU
    // floating-point flush-to-zero behavior.
    let bits = scores[offset];
    let positive_finite = bits != 0u && bits < 0x7f800000u;
    let color = select(vec4<f32>(0.0), vec4<f32>(0.0, 0.8, 1.0, 0.5), positive_finite);
    textureStore(mask, vec2<i32>(id.xy), i32(id.z), color);
}
