// All roots start as their own flat index. Background never joins an edge.
override lanes: u32;
struct Grid { width: u32, height: u32, count: u32, seed: u32 }
@group(0) @binding(0) var<storage, read> grid: Grid;
@group(0) @binding(1) var<storage, read> eligible: array<u32>;
@group(0) @binding(2) var<storage, read_write> parent: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> mask: array<u32>;

@compute @workgroup_size(lanes)
fn initialize(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x < grid.count { atomicStore(&parent[id.x], id.x); }
}

fn root(i: u32) -> u32 {
    var node = i;
    loop {
        let next = atomicLoad(&parent[node]);
        if next == node { break; }
        node = next;
    }
    return node;
}

fn join(a: u32, b: u32) {
    if eligible[b] == 0u { return; }
    loop {
        let x = root(a);
        let y = root(b);
        if x == y { break; }
        // Only link a still-current root. Strictly decreasing indices
        // exclude cycles even when the smaller root moved concurrently.
        let hi = max(x, y);
        if atomicCompareExchangeWeak(&parent[hi], hi, min(x,y)).exchanged { break; }
    }
}

@compute @workgroup_size(lanes)
fn connect(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= grid.count || eligible[i] == 0u { return; }
    let plane = grid.width * grid.height;
    if i % grid.width != 0u { join(i, i - 1u); }
    if i % plane >= grid.width { join(i, i - grid.width); }
    if i >= plane { join(i, i - plane); }
}

@compute @workgroup_size(lanes)
fn select_seed(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= grid.count { return; }
    mask[i] = select(0u, 1u, root(i) == root(grid.seed));
}
