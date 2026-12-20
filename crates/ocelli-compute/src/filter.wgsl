@group(0) @binding(0) var<storage, read> config: vec4<u32>;
@group(0) @binding(1) var<storage, read> plane: array<u32>;
@group(0) @binding(2) var<storage, read_write> result: array<u32>;
override lanes: u32;

@compute @workgroup_size(lanes)
fn apply_filter(@builtin(global_invocation_id) id: vec3<u32>) {
    let w = config.x;
    let h = config.y;
    let p = id.x;
    if (p >= w*h) { return; }
    let centre = plane[p];
    if (centre >= 256u) { result[p] = centre & 255u; return; }

    var v: array<i32,9>;
    for (var k = 0u; k < 9u; k++) {
        // A negative coordinate wraps to UINT_MAX and fails the bounds check.
        let x = p%w + k%3u - 1u;
        let y = p/w + k/3u - 1u;
        v[k] = i32(centre);
        if (x < w && y < h) {
            let sample = plane[y*w+x];
            if (sample < 256u) { v[k] = i32(sample); }
        }
    }
    var level: i32;
    switch config.z {
        case 1u: {
            for (var i = 0u; i <= 4u; i++) {
                for (var j = i+1u; j < 9u; j++) {
                    let a = v[i];
                    v[i] = min(a,v[j]);
                    v[j] = max(a,v[j]);
                }
            }
            level = v[4];
        }
        case 2u, 3u: {
            let blur = (v[0]+v[2]+v[6]+v[8]+2*(v[1]+v[3]+v[5]+v[7])+4*v[4]+8)/16;
            level = select(blur,2*v[4]-blur,config.z == 3u);
        }
        default: {
            let dx = v[2]-v[0]+2*(v[5]-v[3])+v[8]-v[6];
            let dy = v[6]-v[0]+2*(v[7]-v[1])+v[8]-v[2];
            level = (abs(dx)+abs(dy)+2)/4;
        }
    }
    result[p] = (u32(clamp(level,0,255))*config.w+centre*(100u-config.w)+50u)/100u;
}
