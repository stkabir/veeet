struct HighPassParams {
    threshold: f32,
    smooth_width: f32,
    _pad: vec2f,
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var<uniform> params: HighPassParams;

fn luminance(rgb: vec3f) -> f32 {
    return dot(rgb, vec3f(0.2126, 0.7152, 0.0722));
}

@fragment
fn fs_highpass(input: FullscreenOut) -> @location(0) vec4f {
    let texel = textureSample(source, source_sampler, input.uv);
    let luma = luminance(texel.rgb);
    let alpha = smoothstep(
        params.threshold,
        params.threshold + params.smooth_width,
        luma,
    );
    return vec4f(texel.rgb * alpha, 1.0);
}
