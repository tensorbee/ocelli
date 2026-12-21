struct Grid {
    dims_edge: vec4<u32>,
    bricks_x_y: vec4<u32>,
    shape_and_stride: vec4<u32>,
    modality: vec4<f32>,
}

@group(0) @binding(0) var<uniform> grid: Grid;
@group(0) @binding(1) var atlas: texture_3d<ATLAS_SAMPLE>;
@group(0) @binding(2) var<storage, read> cells: array<vec4<u32>>;
@group(0) @binding(3) var<storage, read> axes: array<vec4<i32>>;
@group(0) @binding(4) var<storage, read_write> values: array<f32>;
@group(0) @binding(5) var<storage, read_write> presence: array<u32>;

fn voxel(index: vec3<u32>) -> f32 {
    let edge = grid.dims_edge.w;
    let brick = index / edge;
    let linear = (brick.z * grid.bricks_x_y.y + brick.y) * grid.bricks_x_y.x + brick.x;
    let texel = cells[linear].xyz + index % edge;
    return f32(textureLoad(atlas, vec3<i32>(texel), 0).x);
}

// Split integer and 24-bit fractional components keep subvoxel accuracy
// independent of the distance from the volume origin.
fn trilinear(column: u32, row: u32) -> f32 {
    let row_word = row * 2u;
    let col_word = (grid.shape_and_stride.y + column) * 2u;
    let fixed = axes[row_word + 1u].xyz + axes[col_word + 1u].xyz;
    let whole = axes[row_word].xyz + axes[col_word].xyz + (fixed >> vec3<u32>(24u));
    let last = grid.dims_edge.xyz - 1u;
    let low = vec3<u32>(clamp(whole, vec3<i32>(0), vec3<i32>(last)));
    let fraction = vec3<f32>(fixed & vec3<i32>(16777215)) * (1.0 / 16777216.0);
    let clipped = select(vec3<f32>(0.0), fraction, whole >= vec3<i32>(0));
    let interior = select(vec3<f32>(0.0), clipped, whole < vec3<i32>(last));
    var value = 0.0;
    for (var x = 0u; x < 2u; x++) {
        for (var y = 0u; y < 2u; y++) {
            for (var z = 0u; z < 2u; z++) {
                let corner = vec3<u32>(x, y, z);
                let weights = select(1.0 - interior, interior, corner != vec3<u32>(0u));
                let weight = weights.x * weights.y * weights.z;
                if weight != 0.0 {
                    value += weight * voxel(low + corner);
                }
            }
        }
    }
    return value;
}

override lanes: u32;

@compute @workgroup_size(lanes)
fn reslice(@builtin(global_invocation_id) invocation: vec3<u32>) {
    let row = invocation.y;
    let first_column = invocation.x * 4u;
    if first_column >= grid.shape_and_stride.x {
        return;
    }
    let span = vec2<u32>(u32(axes[row * 2u].w), u32(axes[row * 2u + 1u].w));
    var mask = 0u;
    for (var lane = 0u; lane < 4u; lane++) {
        let column = first_column + lane;
        if column >= grid.shape_and_stride.x {
            break;
        }
        let pixel = row * grid.shape_and_stride.z + column;
        var sample = 0.0;
        if column >= span.x && column < span.y {
            sample = trilinear(column, row);
            sample = sample * grid.modality.x + grid.modality.y;
            mask = mask | (255u << (lane * 8u));
        }
        values[pixel] = sample;
    }
    presence[row * grid.shape_and_stride.w + invocation.x] = mask;
}
