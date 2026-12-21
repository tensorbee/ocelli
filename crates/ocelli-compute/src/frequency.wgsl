// Exact frequencies of validated integer modality offsets.
@group(0) @binding(0) var<storage, read> offsets: array<u32>;
@group(0) @binding(1) var<storage, read_write> counts: array<atomic<u32>>;
override lanes: u32;

@compute @workgroup_size(lanes)
fn count_offsets(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x < arrayLength(&offsets) {
        atomicAdd(&counts[offsets[id.x]], 1u);
    }
}
