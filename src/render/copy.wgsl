@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

@fragment
fn fs_copy(input: FullscreenOut) -> @location(0) vec4f {
    let texel = textureSample(source, source_sampler, input.uv);
    // El blend material de Vizz usa AdditiveBlending con el factor alfa
    // efectivamente recortado a 1; el RGB del bloom se suma completo.
    return vec4f(texel.rgb, 1.0);
}
