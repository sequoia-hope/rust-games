in vec3 v_world;
in vec3 v_rel;
in vec3 v_normal;
in vec3 v_albedo;
flat in int v_look;

uniform vec3 u_color;       // multiplies the albedo (linear)
uniform vec4 u_tint;        // rgb: light added (highlights); a: opacity
uniform float u_keep;       // 1: stays when the room fades (the orb, hands)

out vec4 o_color;

// The looks (`mesh::Look`).
#define PLAIN 0
#define FLOOR 1
#define WOOD 2
#define WALL 3
#define METAL 4
#define GLOW 5
#define HOLE 6
#define GHOST 7
#define CLOUD 8
#define LEAF 9
#define RAIN 10
#define MOTE 11

float hash(vec2 p) {
    vec3 p3 = fract(vec3(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

// 1 on a line at every whole `x`, `width` either side, antialiased.
float lines(float x, float width) {
    float d = abs(fract(x + 0.5) - 0.5);
    float w = fwidth(x);
    return 1.0 - smoothstep(width, width + 1.5 * w, d);
}

vec3 detail(vec3 albedo, vec3 p, vec3 n) {
    vec2 uv = abs(n.y) > 0.6 ? p.xz : (abs(n.x) > abs(n.z) ? p.zy : p.xy);
    if (v_look == FLOOR) {
        float grid = max(lines(uv.x, 0.004), lines(uv.y, 0.004));
        return albedo * (0.9 + 0.2 * noise(uv * 3.0)) * (1.0 - 0.3 * grid);
    }
    if (v_look == WOOD) {
        float k = 0.85 + 0.25 * hash(vec2(floor(uv.x / 0.12), 3.0));
        float grain = 0.9 + 0.12 * noise(vec2(uv.x * 40.0, uv.y * 2.0));
        return albedo * k * grain;
    }
    if (v_look == WALL) {
        return albedo * (0.94 + 0.08 * noise(uv * 7.0));
    }
    if (v_look == LEAF) {
        // Dappled, the pattern fixed to the leaves' place (not sliding
        // under them as they sway).
        return albedo * (0.82 + 0.3 * noise(floor(p.xz * 2.0) * 0.37 + p.y));
    }
    return albedo;
}

// How much of the sky and sun reach `p` past the soft shadows above it.
float shade(vec3 p, vec3 n) {
    if (n.y < 0.5) {
        return 1.0;
    }
    float lit = 1.0;
    for (int i = 0; i < 8; i++) {
        vec4 b = u_blobs[i];
        float h = b.y - p.y;
        if (b.w <= 0.0 || h < 0.005 || h > 1.2) {
            continue;
        }
        float d = length(p.xz - b.xz);
        float r = b.w * (1.0 + 0.6 * h);
        float s = 1.0 - smoothstep(0.3 * r, r, d);
        lit *= 1.0 - 0.55 * s * (1.0 - h / 1.2);
    }
    return lit;
}

void main() {
    float keep = max(u_keep, 1.0 - u_params.x);
    float a = u_tint.a * keep;
    if (v_look == HOLE) {
        if (u_params.y > 0.5) {
            // The real room shows through.
            o_color = vec4(0.0);
        } else {
            // No passthrough: a dark screen with slow scanlines.
            float l = 0.04 + 0.03 * lines(v_world.y * 40.0 + u_params.z, 0.2);
            o_color = vec4(vec3(l) * a * (1.0 - u_params.w), a);
        }
        return;
    }
    vec3 n = normalize(v_normal);
    vec3 albedo = detail(v_albedo * u_color, v_world, n);
    vec3 c;
    if (v_look == GHOST) {
        // A hand: faintly lit and see-through face on, bright and solid at
        // the rim where it is seen edge-on.
        float rim = 1.0 - abs(dot(n, normalize(-v_rel)));
        float sun = max(dot(n, u_sun.xyz), 0.0);
        c = albedo * (0.35 + 0.35 * sun) + albedo * 1.4 * rim * rim;
        a *= 0.45 + 0.55 * rim;
    } else if (v_look == CLOUD) {
        // Billows: two octaves of noise drifting sideways, darker low down
        // where the rain hangs, a cold sky-lit rim on the top edge.
        vec2 q = v_world.xy * vec2(0.06, 0.09) + vec2(u_params.z * 0.03, 0.0);
        float b = 0.65 * noise(q) + 0.35 * noise(q * 2.7 + 5.1);
        float low = clamp((v_world.y + 10.0) / 50.0, 0.0, 1.0);
        vec3 sky = mix(u_ground.rgb, u_zenith.rgb, 0.4 + 0.6 * low);
        c = albedo * (0.35 + 0.9 * b) * (0.5 + 0.5 * low) + sky * 0.25 * b;
    } else if (v_look == RAIN) {
        // A streak of the sky's light.
        c = mix(u_zenith.rgb, u_horizon.rgb, 0.5) * 1.6 + vec3(0.25);
        a *= 0.3;
    } else if (v_look == MOTE) {
        c = albedo * 3.0;
        a *= 0.85;
    } else if (v_look == GLOW) {
        // Bright at the rim where it is seen edge-on, breathing slowly.
        float rim = 1.0 - abs(dot(n, normalize(-v_rel)));
        c = albedo * (1.6 + 3.0 * rim * rim) * (0.9 + 0.1 * sin(u_params.z * 2.0));
    } else {
        float sun = max(dot(n, u_sun.xyz), 0.0);
        float lit = shade(v_world, n);
        vec3 sky = mix(u_ground.rgb, u_zenith.rgb, 0.5 * n.y + 0.5);
        c = albedo * (u_sun_color.rgb * sun * lit + sky * (0.4 + 0.6 * lit));
        if (v_look == METAL) {
            vec3 v = normalize(-v_rel);
            vec3 h = normalize(v + u_sun.xyz);
            c += u_sun_color.rgb * 0.25 * pow(max(dot(n, h), 0.0), 40.0);
        }
    }
    c += u_tint.rgb;
    float f = 1.0 - exp(-u_horizon.w * length(v_rel));
    if (v_look == CLOUD) {
        f *= 0.25;
    }
    c = mix(c, u_horizon.rgb, f);
    o_color = vec4(tonemap(c) * a * (1.0 - u_params.w), a);
}
