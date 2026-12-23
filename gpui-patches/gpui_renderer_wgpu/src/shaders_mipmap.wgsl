// Added by HavasuUI; not part of the original GPUI. Licensed under Apache-2.0.
// HavasuUI addition: halves a mip level of the backdrop that glass samples.

@group(0) @binding(0) var t_source: texture_2d<f32>;
@group(0) @binding(1) var s_source: sampler;

struct MipmapVarying {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_mipmap(@builtin(vertex_index) vertex_id: u32) -> MipmapVarying {
    // One triangle that covers the whole target.
    let uv = vec2<f32>(f32((vertex_id << 1u) & 2u), f32(vertex_id & 2u));
    var out: MipmapVarying;
    out.position = vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    out.uv = uv;
    return out;
}

@fragment
fn fs_mipmap(input: MipmapVarying) -> @location(0) vec4<f32> {
    return textureSampleLevel(t_source, s_source, input.uv, 0.0);
}
