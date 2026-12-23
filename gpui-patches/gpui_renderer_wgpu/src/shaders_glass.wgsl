// Added by HavasuUI; not part of the original GPUI. Licensed under Apache-2.0.
// HavasuUI addition: glass that refracts and blurs the frame beneath it.
//
// The same shader exists in Metal (gpui_platform_apple/src/shaders.metal) and HLSL
// (gpui_renderer_d3d11/src/shaders.hlsl). Keep the three in step.
//
// Concatenated after `shaders.wgsl`. The backdrop is bound as `t_sprite`, which only the sprite
// pipelines use otherwise.

struct Glass {
    order: u32,
    // 1 for a hexagon.
    outline: u32,
    opacity: f32,
    magnification: f32,
    bounds: Bounds,
    extent: Bounds,
    content_mask: Bounds,
    corner_radii: Corners,
    tint: vec4<f32>,
    rim: vec4<f32>,
    // Blur radius, refraction height, refraction amount, dispersion.
    optics: vec4<f32>,
    // Saturation, brightness, inner glow, inner glow radius.
    tone: vec4<f32>,
    // Rim width, rim ambient, direction towards the light.
    light: vec4<f32>,
    // Shadow, shadow radius, shadow offset, contact shadow.
    shadow: vec4<f32>,
    // Position relative to the center, glow, glow radius.
    touch: vec4<f32>,
    // xx, xy, yy, even light.
    inverse_stretch: vec4<f32>,
    // Offset, contrast, highlights.
    shift: vec4<f32>,
}

struct GlassVarying {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) glass_id: u32,
}

@vertex
fn vs_glass(@builtin(vertex_index) vertex_id: u32, @builtin(instance_index) instance_id: u32) -> GlassVarying {
    let unit_vertex = vec2<f32>(f32(vertex_id & 1u), 0.5 * f32(vertex_id & 2u));
    let glass = load_glass(instance_id);
    // Leave room for the shadow and for antialiasing.
    var outset = 3.0;
    if (glass.shadow.x > 0.0) {
        outset += 2.5 * glass.shadow.y + abs(glass.shadow.z);
    }
    let position = glass.extent.origin - outset + unit_vertex * (glass.extent.size + 2.0 * outset);

    var out: GlassVarying;
    out.position = to_device_position_impl(position);
    out.glass_id = instance_id;
    return out;
}

// Distance to an upright hexagon with rounded corners. Its flat sides touch the bounds.
fn glass_hexagon(p: vec2<f32>, apothem: f32, radius: f32) -> f32 {
    let side = vec3<f32>(-0.8660254, 0.5, 0.5773503);
    // Folded so that every side is the topmost one of a hexagon with flat sides up.
    var q = abs(p.yx);
    q -= 2.0 * min(dot(side.xy, q), 0.0) * side.xy;
    let inner = apothem - radius;
    q -= vec2<f32>(clamp(q.x, -side.z * inner, side.z * inner), inner);
    return length(q) * sign(q.y) - radius;
}

fn glass_rounded_rect(p: vec2<f32>, half_size: vec2<f32>, radii: Corners) -> f32 {
    let left = select(radii.bottom_left, radii.top_left, p.y < 0.0);
    let right = select(radii.bottom_right, radii.top_right, p.y < 0.0);
    let radius = select(right, left, p.x < 0.0);
    let q = abs(p) - half_size + radius;
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - radius;
}

// Distance to the undeformed shape from where a deformed point came from.
fn glass_warped_distance(p: vec2<f32>, half_size: vec2<f32>, glass: Glass) -> f32 {
    var source = p - glass.shift.xy;
    let inverse = glass.inverse_stretch;
    source = vec2<f32>(
        inverse.x * source.x + inverse.y * source.y,
        inverse.y * source.x + inverse.z * source.y,
    );
    if (glass.outline == 1u) {
        return glass_hexagon(source, half_size.x, glass.corner_radii.top_left);
    }
    return glass_rounded_rect(source, half_size, glass.corner_radii);
}

struct GlassShape {
    // Negative inside.
    distance: f32,
    normal: vec2<f32>,
    coverage: f32,
    // Opacity of the black shadow, outside of the glass.
    shadow: f32,
    from_center: vec2<f32>,
}

fn glass_shape(position: vec2<f32>, glass: Glass) -> GlassShape {
    let half_size = 0.5 * glass.bounds.size;
    let p = position - glass.bounds.origin - half_size;

    var shape: GlassShape;
    shape.from_center = p;
    let raw = glass_warped_distance(p, half_size, glass);
    // Stretching the shape also stretches its distances. Dividing by how fast they change makes
    // them pixels again, and the direction they change in is the normal.
    let dx = vec2<f32>(0.5, 0.0);
    let dy = vec2<f32>(0.0, 0.5);
    let gradient = vec2<f32>(
        glass_warped_distance(p + dx, half_size, glass) - glass_warped_distance(p - dx, half_size, glass),
        glass_warped_distance(p + dy, half_size, glass) - glass_warped_distance(p - dy, half_size, glass),
    );
    let slope = max(length(gradient), 1e-3);
    shape.normal = gradient / slope;
    shape.distance = raw / max(slope, 0.25);

    let clip_distance = distance_from_clip_rect_impl(position, glass.content_mask);
    let clip = select(1.0, 0.0, any(clip_distance < vec4<f32>(0.0)));
    let inside = saturate(0.5 - shape.distance);
    shape.coverage = inside * clip * glass.opacity;

    var shadow = 0.0;
    if (glass.shadow.x > 0.0) {
        let offset = p - vec2<f32>(0.0, glass.shadow.z);
        let below = max(glass_warped_distance(offset, half_size, glass), 0.0) / glass.shadow.y;
        shadow = glass.shadow.x * exp(-2.0 * below * below);
    }
    let contact = max(shape.distance, 0.0);
    shadow = max(shadow, glass.shadow.w * exp(-0.8 * contact * contact));
    shape.shadow = shadow * clip * glass.opacity * (1.0 - inside);
    return shape;
}

@fragment
fn fs_glass_erase(input: GlassVarying) -> @location(0) vec4<f32> {
    let shape = glass_shape(input.position.xy, load_glass(input.glass_id));
    return vec4<f32>(0.0, 0.0, 0.0, shape.coverage + shape.shadow);
}

fn glass_sample_backdrop(position: vec2<f32>, blur_radius: f32) -> vec4<f32> {
    if (blur_radius < 0.5) {
        return textureSampleLevel(t_sprite, s_sprite, position / globals.viewport_size, 0.0);
    }
    // A few samples of a small mip level, spread over the blur's disk in a golden angle spiral.
    let count = 16;
    let lod = max(log2(blur_radius * 0.5), 0.0);
    var sum = vec4<f32>(0.0);
    var weight_sum = 0.0;
    for (var i = 0; i < count; i++) {
        let r = sqrt((f32(i) + 0.5) / f32(count));
        let angle = f32(i) * 2.39996323;
        let weight = exp(-2.0 * r * r);
        let offset = vec2<f32>(cos(angle), sin(angle)) * r * blur_radius;
        sum += weight * textureSampleLevel(t_sprite, s_sprite, (position + offset) / globals.viewport_size, lod);
        weight_sum += weight;
    }
    return sum / weight_sum;
}

// Premultiplied source-over.
fn glass_over(below: vec4<f32>, color: vec3<f32>, alpha: f32) -> vec4<f32> {
    return vec4<f32>(color * alpha, alpha) + below * (1.0 - alpha);
}

@fragment
fn fs_glass(input: GlassVarying) -> @location(0) vec4<f32> {
    let glass = load_glass(input.glass_id);
    var position = input.position.xy;
    let shape = glass_shape(position, glass);
    let shadow = vec4<f32>(0.0, 0.0, 0.0, shape.shadow);
    if (shape.coverage <= 0.0) {
        return shadow;
    }
    let depth = max(-shape.distance, 0.0);

    // The edge curves down like a quarter circle, so it bends light more the closer it gets to
    // the rim. It samples further inside, which is what makes glass look thick.
    let slope = saturate(1.0 - depth / glass.optics.y);
    let bend = (1.0 - sqrt(max(1.0 - slope * slope, 0.0))) * glass.optics.z;
    // Magnified around the center of the glass, wherever that has moved.
    let to_center = shape.from_center - glass.shift.xy;
    position -= to_center * (1.0 - 1.0 / glass.magnification);
    var color = glass_sample_backdrop(position - shape.normal * bend, glass.optics.x);
    if (glass.optics.w > 0.0 && abs(bend) > 0.25) {
        let spread = 0.35 * glass.optics.w;
        let red = glass_sample_backdrop(position - shape.normal * bend * (1.0 - spread), glass.optics.x);
        let blue = glass_sample_backdrop(position - shape.normal * bend * (1.0 + spread), glass.optics.x);
        color = vec4<f32>(red.r, color.g, blue.b, max(color.a, max(red.a, blue.a)));
    }

    let luminance = dot(color.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let tone = glass.tone.y * color.a + (glass.shift.z - 1.0) * luminance
        + glass.shift.w * luminance * luminance / max(color.a, 0.001);
    let toned = mix(vec3<f32>(luminance), color.rgb, glass.tone.x) + tone;
    color = vec4<f32>(clamp(toned, vec3<f32>(0.0), vec3<f32>(color.a)), color.a);
    color = glass_over(color, glass.tint.rgb, glass.tint.a);

    // Light enters on the side that faces it and leaves on the opposite one.
    let facing = dot(shape.normal, glass.light.zw);
    let lit = mix(glass.light.y, 1.0, facing * facing * facing * facing);
    let glow = saturate(1.0 - depth / glass.tone.w);
    color = glass_over(color, vec3<f32>(1.0), glass.tone.z * glow * glow * lit);

    let from_touch = (shape.from_center - glass.touch.xy - glass.shift.xy) / glass.touch.w;
    color = glass_over(color, vec3<f32>(1.0), glass.inverse_stretch.w + glass.touch.z * exp(-dot(from_touch, from_touch)));

    let rim = saturate(glass.light.x + 0.5 - depth);
    color = glass_over(color, glass.rim.rgb, glass.rim.a * rim * lit);

    return color * shape.coverage + shadow;
}
