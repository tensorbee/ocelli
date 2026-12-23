struct Region {
    // XYZ lower corner in the volume and nominal edge of an atlas brick.
    origin_edge: vec4<u32>,
    extent: vec4<u32>,
    first_brick: vec4<u32>,
    brick_count: vec4<u32>,
    // Volume session's resolved modality slope and intercept.
    rescale: vec4<f32>,
    atlas_origins: array<vec4<u32>>,
}

@group(0) @binding(0) var atlas: texture_3d<SAMPLE_TYPE>;
@group(0) @binding(1) var<storage, read> region: Region;
@group(0) @binding(2) var<storage, read_write> tensor: array<f32>;

override lanes: u32;

@compute @workgroup_size(lanes)
fn pack(@builtin(global_invocation_id) offset: vec3<u32>) {
    if any(offset >= region.extent.xyz) {
        return;
    }
    let voxel = offset + region.origin_edge.xyz;
    let edge = region.origin_edge.w;
    let brick = voxel / edge - region.first_brick.xyz;
    let count = region.brick_count.xyz;
    let index = (brick.z * count.y + brick.y) * count.x + brick.x;
    let texel = region.atlas_origins[index].xyz + voxel % edge;
    let stored = f32(textureLoad(atlas, vec3<i32>(texel), 0).r);
    let destination = (offset.z * region.extent.y + offset.y) * region.extent.x + offset.x;
    tensor[destination] = stored * region.rescale.x + region.rescale.y;
}
