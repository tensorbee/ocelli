struct SurfaceView {
    clip_right: vec4<f32>,
    clip_up: vec4<f32>,
    clip_depth: vec4<f32>,
    linear_colour: vec4<f32>,
}

@group(0) @binding(0) var<uniform> surface: SurfaceView;

@vertex
fn solid_surface_vertex(@location(0) vertex: vec3<f32>) -> @builtin(position) vec4<f32> {
    let local = vec4<f32>(vertex, 1.0);
    return vec4<f32>(
        dot(surface.clip_right, local),
        dot(surface.clip_up, local),
        dot(surface.clip_depth, local),
        1.0,
    );
}

@fragment
fn solid_surface_fragment() -> @location(0) vec4<f32> {
    // F-315. `unorm8.wgsl` is prepended and rounds an 8-bit unorm tie half up.
    return unorm8_store(unorm8_unit(surface.linear_colour.rgb), 1.0);
}
