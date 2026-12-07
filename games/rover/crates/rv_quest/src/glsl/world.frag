in vec3 v_world;
in vec3 v_rel;
in vec3 v_normal;
in vec3 v_albedo;
flat in int v_look;

out vec4 o_color;

// The looks (`mesh::Look`).
#define PLAIN 0
#define CONCRETE 1
#define DIRT 2
#define WOOD 3
#define ROCK 4
#define GRASS 5
#define GLOW 6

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

float fbm(vec2 p) {
    return 0.5 * noise(p) + 0.3 * noise(p * 2.13 + 7.3) + 0.2 * noise(p * 4.37 + 1.7);
}

// 1 on a line at every whole `x`, `width` either side, antialiased.
float lines(float x, float width) {
    float d = abs(fract(x + 0.5) - 0.5);
    float w = fwidth(x);
    return 1.0 - smoothstep(width, width + 1.5 * w, d);
}

// The surface's own detail on its colour.
vec3 detail(vec3 albedo, vec3 p, vec3 n) {
    vec2 uv = abs(n.y) > 0.6 ? p.xz : (abs(n.x) > abs(n.z) ? p.zy : p.xy);
    if (v_look == CONCRETE) {
        // A line every metre: what the eye reads speed from.
        float grid = max(lines(uv.x, 0.006), lines(uv.y, 0.006));
        return albedo * (0.88 + 0.24 * fbm(uv * 3.0)) * (1.0 - 0.35 * grid);
    }
    if (v_look == DIRT) {
        return albedo * (0.84 + 0.32 * fbm(uv * 6.0));
    }
    if (v_look == WOOD) {
        // Planks 20 cm wide along Z, each its own shade.
        float k = 0.82 + 0.3 * hash(vec2(floor(uv.x / 0.2), 3.0));
        float grain = 0.9 + 0.12 * noise(vec2(uv.x * 45.0, uv.y * 2.0));
        return albedo * k * grain * (1.0 - 0.55 * lines(uv.x / 0.2, 0.025));
    }
    if (v_look == ROCK) {
        return albedo * (0.68 + 0.64 * fbm(p.xz * 5.0 + p.y * 3.0));
    }
    if (v_look == GRASS) {
        return albedo * (0.7 + 0.6 * fbm(uv * 0.6)) * (0.9 + 0.2 * noise(uv * 9.0));
    }
    return albedo;
}

// How much of Rover's footprint covers the flat point `xz`, edges `soft`.
float footprint(vec2 xz, float soft) {
    vec2 f = u_shadow_dims.xy;
    vec2 r = vec2(-f.y, f.x);
    vec2 d = xz - u_shadow_pos.xz;
    vec2 l = abs(vec2(dot(d, r), dot(d, f)));
    vec2 e = l - vec2(u_shadow_dims.w, u_shadow_dims.z) + soft;
    float dist = length(max(e, 0.0)) + min(max(e.x, e.y), 0.0) - soft;
    return 1.0 - smoothstep(-soft, soft, dist);
}

void main() {
    vec3 n = normalize(v_normal);
    vec3 albedo = detail(v_albedo, v_world, n);
    float sun = max(dot(n, u_sun.xyz), 0.0);
    float ao = 1.0;
    // Rover's shadow and the dark under it, on the world (not on itself).
    float h = u_shadow_pos.y - v_world.y;
    if (v_look >= CONCRETE && v_look <= GRASS && u_shadow_pos.w > 0.0 && h > 0.0) {
        vec2 lit = v_world.xz + u_sun.xz * (h / max(u_sun.y, 0.2));
        sun *= 1.0 - 0.85 * footprint(lit, 0.05 + 0.12 * h) * (1.0 - smoothstep(0.6, 2.0, h));
        ao = 1.0 - 0.6 * footprint(v_world.xz, 0.18) * (1.0 - smoothstep(0.3, 1.0, h));
    }
    vec3 sky = mix(u_ground.rgb, u_zenith.rgb, 0.5 * n.y + 0.5);
    vec3 c = albedo * (u_sun_color.rgb * sun + sky * ao);
    if (v_look == GLOW) {
        c = albedo * 4.0;
    }
    float f = 1.0 - exp(-u_horizon.w * length(v_rel));
    c = mix(c, u_horizon.rgb, f);
    o_color = vec4(tonemap(c), 1.0);
}
