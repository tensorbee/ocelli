// F-315. The 8-bit unorm store rounds a tie half up here, not in the driver.
//
// Vulkan's float to unorm conversion returns one of the two closest codes and
// only should round to nearest. WebGPU calls the choice implementation
// defined. So a channel of exactly `(k + 0.5) / 255` may store k or k + 1,
// and two conformant drivers disagree. WGSL division is also 2.5 ULP, so a
// value divided down to `[0, 1]` before the store can miss the tie it should
// have hit, for example `255 / 255` measured as 0.99999994 on one adapter.
//
// With `unorm8_target` true the colour is carried as display codes in
// `[0, 255]`, the domain the CPU composites in, and `unorm8_code` rounds a
// code with `display_index`'s rule, `floor(x + 0.5)` clamped to `0 ..= 255`,
// a NaN or a value at or below 0 giving 0. The store then receives `n / 255`,
// and `255 * (n / 255)` lies within 1e-5 of n, so no tie is left for the
// driver to decide.
//
// With `unorm8_target` false every helper returns the value the shader wrote
// before F-315, so a float target's readback is unchanged.
//
// `unorm8_target` has no default. Every pipeline built from a module that
// includes this text supplies it, so a pipeline cannot omit it silently.

override unorm8_target : bool;

// One channel code, rounded half up and clamped.
fn unorm8_code(code : f32) -> f32 {
    if (!(code > 0.0)) {
        return 0.0;
    }
    if (code >= 255.0) {
        return 255.0;
    }
    return floor(code + 0.5);
}

// A windowed display value in the carried domain: the code
// `255 * (display - ymin) / (ymax - ymin)` on an 8-bit target, exact when the
// output range is 255, otherwise the unit value the shader wrote before.
fn unorm8_window(display : f32, ymin : f32, ymax : f32) -> f32 {
    let range = ymax - ymin;
    if (!unorm8_target) {
        // The window's own ends are exact. `range / range` is 2.5 ULP in
        // WGSL and measured 0.99999994 on the Quadro P400, so a white sample
        // would carry less than 1 and its premultiplied colour would miss
        // its alpha. A value at `ymax` is 1 and at `ymin` is 0, which is the
        // correctly rounded quotient, and only the interior divides.
        if (range > 0.0 && display == ymax) {
            return 1.0;
        }
        if (range > 0.0 && display == ymin) {
            return 0.0;
        }
        return select(0.0, (display - ymin) / range, range > 0.0);
    }
    if (range == 255.0) {
        return display - ymin;
    }
    return select(0.0, (display - ymin) * 255.0 / range, range > 0.0);
}

// A texel read from an `Rgba8Unorm` table in the carried domain. Its value is
// within a few ULP of `n / 255`, so `255 * value` is within 1e-4 of n and the
// rounding recovers n exactly.
fn unorm8_table(texel : vec3<f32>) -> vec3<f32> {
    if (!unorm8_target) {
        return texel;
    }
    return floor(texel * 255.0 + vec3<f32>(0.5));
}

// A whole byte `0 ..= 255` in the carried domain.
fn unorm8_byte(byte : f32) -> f32 {
    if (!unorm8_target) {
        // Byte 255 is exactly 1, for the reason `unorm8_window` gives.
        if (byte == 255.0) {
            return 1.0;
        }
        return byte / 255.0;
    }
    return byte;
}

// A unit value in the carried domain.
fn unorm8_unit(unit : vec3<f32>) -> vec3<f32> {
    if (!unorm8_target) {
        return unit;
    }
    return unit * 255.0;
}

// The colour target's value. `rgb` is in the carried domain and `alpha` is a
// unit value on both targets.
fn unorm8_store(rgb : vec3<f32>, alpha : f32) -> vec4<f32> {
    if (!unorm8_target) {
        return vec4<f32>(rgb, alpha);
    }
    let codes = vec4<f32>(
        unorm8_code(rgb.r),
        unorm8_code(rgb.g),
        unorm8_code(rgb.b),
        unorm8_code(alpha * 255.0),
    );
    return codes / 255.0;
}
