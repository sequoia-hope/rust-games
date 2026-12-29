// The workshop's surfaces: the standard material's light, with the baked light
// under it. `rv_quest`'s world.frag draws the same looks; keep them alike.
//
// A corner of the level carries its colour (its look in the alpha) and its
// light: the lamps' red and green in the first UVs, their blue and the sky in
// the second. What moves has a probe's light in the material instead.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    mesh_view_bindings::view,
}
#ifdef PREPASS_PIPELINE
#import bevy_pbr::{
    prepass_io::{VertexOutput, FragmentOutput},
    pbr_deferred_functions::deferred_output,
}
#else
#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}
#endif

struct Baked {
    // A moving thing's: the lamps' light, and the sky.
    probe: vec4<f32>,
    // x: 1 for a moving thing; y: nothing above this height; z: the lamps'
    // strength on this renderer's scale.
    how: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> baked: Baked;

fn hash(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    return 0.5 * noise(p) + 0.3 * noise(p * 2.13 + 7.3) + 0.2 * noise(p * 4.37 + 1.7);
}

// 1 on a line at every whole `x`, `width` either side; `w` is x's step
// from pixel to pixel.
fn lines(x: f32, width: f32, w: f32) -> f32 {
    let d = abs(fract(x + 0.5) - 0.5);
    return 1.0 - smoothstep(width, width + 1.5 * w, d);
}

fn detail(albedo: vec3<f32>, look: i32, p: vec3<f32>, n: vec3<f32>, dp: vec3<f32>) -> vec3<f32> {
    var uv = p.xy;
    var dw = dp.xy;
    if abs(n.y) > 0.6 {
        uv = p.xz;
        dw = dp.xz;
    } else if abs(n.x) > abs(n.z) {
        uv = p.zy;
        dw = dp.zy;
    }
    switch look {
        case 1: {
            let grid = max(lines(uv.x, 0.006, dw.x), lines(uv.y, 0.006, dw.y));
            return albedo * (0.88 + 0.24 * fbm(uv * 3.0)) * (1.0 - 0.35 * grid);
        }
        case 2: { return albedo * (0.84 + 0.32 * fbm(uv * 6.0)); }
        case 3: {
            let k = 0.82 + 0.3 * hash(vec2(floor(uv.x / 0.2), 3.0));
            let grain = 0.9 + 0.12 * noise(vec2(uv.x * 45.0, uv.y * 2.0));
            return albedo * k * grain * (1.0 - 0.55 * lines(uv.x / 0.2, 0.025, dw.x / 0.2));
        }
        case 4: { return albedo * (0.68 + 0.64 * fbm(p.xz * 5.0 + p.y * 3.0)); }
        case 5: { return albedo * (0.7 + 0.6 * fbm(uv * 0.6)) * (0.9 + 0.2 * noise(uv * 9.0)); }
        case 7: {
            let row = floor(uv.y / 0.2);
            let x = uv.x / 0.4 + 0.5 * (row - 2.0 * floor(0.5 * row));
            let joint = max(lines(x, 0.012, dw.x / 0.4), lines(uv.y / 0.2, 0.024, dw.y / 0.2));
            let k = 0.9 + 0.14 * hash(vec2(floor(x), row));
            return albedo * k * (0.92 + 0.16 * noise(uv * 38.0)) * (1.0 - 0.3 * joint);
        }
        case 8: {
            let front = abs(n.y) <= 0.3 && abs(n.x) <= abs(n.z);
            let along = select(p.z, p.x, front);
            let rib = 0.5 + 0.5 * sin(along * 78.54);
            let w = clamp(select(dp.z, dp.x, front) * 14.0, 0.0, 1.0);
            let rust = smoothstep(0.62, 0.85, fbm(uv * 1.3 + 4.0));
            return mix(albedo, vec3(0.22, 0.09, 0.04), 0.45 * rust)
                * mix(0.68 + 0.44 * rib, 0.9, w);
        }
        case 9: {
            let stones = noise(uv * 26.0);
            let near = clamp(1.0 - 9.0 * dw.x, 0.0, 1.0);
            let c = 0.78 + 0.42 * fbm(uv * 0.9);
            return albedo * c
                * mix(1.0, 0.72 + 0.5 * stones + 0.25 * step(0.8, stones), near);
        }
        case 10: { return albedo * (0.93 + 0.12 * noise(uv * vec2(3.0, 9.0))); }
        case 11: {
            let near = clamp(1.0 - 60.0 * dw.x, 0.0, 1.0);
            let weave = sin(uv.x * 700.0) * sin(uv.y * 700.0);
            return albedo * (0.9 + 0.16 * noise(uv * 11.0) + 0.12 * weave * near);
        }
        case 12: {
            let joint = max(lines(uv.x / 3.0 + 0.5, 0.0015, dw.x / 3.0),
                            lines(uv.y / 3.0, 0.0015, dw.y / 3.0));
            let stain = smoothstep(0.55, 0.8, fbm(uv * 0.8 + 11.0));
            return albedo * (0.9 + 0.2 * fbm(uv * 2.2)) * (1.0 - 0.22 * stain)
                * (1.0 - 0.45 * joint);
        }
        case 13: {
            return albedo * (0.86 + 0.2 * noise(uv * 9.0) + 0.08 * noise(uv * 41.0));
        }
        case 14: {
            // Needles gone brown, with pale leaves and twigs lying on them.
            let near = clamp(1.0 - 9.0 * dw.x, 0.0, 1.0);
            let c = albedo * (0.7 + 0.55 * fbm(uv * 0.45));
            let litter = step(0.74, noise(uv * 17.0));
            return mix(c, c * vec3(1.35, 1.28, 1.05), near * litter)
                * mix(1.0, 0.78 + 0.44 * noise(uv * 43.0), near);
        }
        case 15: {
            // Deep furrows up and down the trunk.
            let near = clamp(1.0 - 16.0 * dw.x, 0.0, 1.0);
            let ridge = noise(vec2(uv.x * 17.0, uv.y * 0.9 + 3.0));
            let band = 0.88 + 0.24 * noise(vec2(uv.x * 2.5, uv.y * 0.35));
            return albedo * band * mix(0.86, 0.5 + 0.8 * ridge, near);
        }
        case 16: {
            let near = clamp(1.0 - 4.0 * dp.x, 0.0, 1.0);
            return albedo * (0.62 + 0.7 * fbm(p.xz * 1.6 + p.y * 0.9))
                * mix(1.0, 0.8 + 0.4 * noise(p.xz * 7.0 + p.y * 5.0), near);
        }
        case 17: {
            let near = clamp(1.0 - 9.0 * dw.x, 0.0, 1.0);
            return albedo * (0.88 + 0.24 * fbm(uv * 0.7))
                * mix(1.0, 0.86 + 0.28 * noise(uv * 31.0), near);
        }
        case 18: { return albedo * (0.78 + 0.44 * noise(p.xz * 11.0 + p.y * 7.0)); }
        default: { return albedo; }
    }
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let p = in.world_position.xyz;
    let dp = fwidth(p);
    if p.y > baked.how.y {
        discard;
    }
    var pbr = pbr_input_from_standard_material(in, is_front);
    var lamps = baked.probe.rgb;
    var sky = baked.probe.a;
    var glow = false;
#ifdef VERTEX_COLORS
    let look = i32(round(in.color.a * 255.0));
    let c = detail(in.color.rgb, look, p, normalize(in.world_normal), dp);
    pbr.material.base_color = vec4(c, 1.0);
    let metal = look == 10 || look == 8;
    pbr.material.perceptual_roughness = select(0.88, 0.42, metal);
    pbr.material.metallic = select(0.0, 0.25, metal);
    glow = look == 6;
#ifdef VERTEX_UVS_B
    if baked.how.x < 0.5 {
        lamps = vec3(in.uv, in.uv_b.x);
        sky = in.uv_b.y;
    }
#endif
#endif
    pbr.diffuse_occlusion = vec3(sky);
    pbr.specular_occlusion = sky;
#ifdef PREPASS_PIPELINE
    return deferred_output(in, pbr);
#else
    var out: FragmentOutput;
    let base = pbr.material.base_color.rgb;
    if glow {
        out.color = vec4(base * 3.2 * baked.how.z, 1.0);
    } else {
        out.color = apply_pbr_lighting(pbr);
        out.color = vec4(out.color.rgb + base * lamps * baked.how.z, 1.0);
    }
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
#endif
}
