in vec3 v_world;
in vec3 v_rel;
in vec3 v_normal;
in vec3 v_albedo;
in vec3 v_lamps;
in vec2 v_day;
flat in int v_look;

uniform vec4 u_item;

out vec4 o_color;

// The looks (`mesh::Look`).
#define PLAIN 0
#define CONCRETE 1
#define DIRT 2
#define WOOD 3
#define ROCK 4
#define GRASS 5
#define GLOW 6
#define BLOCK 7
#define TIN 8
#define GRAVEL 9
#define METAL 10
#define FABRIC 11
#define SLAB 12
#define TIMBER 13
#define DUFF 14
#define BARK 15
#define NEEDLES 16
#define ASPHALT 17
#define FROND 18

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
    if (v_look == BLOCK) {
        // Cinder blocks 40 by 20 cm, laid half over half.
        float row = floor(uv.y / 0.2);
        float x = uv.x / 0.4 + 0.5 * mod(row, 2.0);
        float joint = max(lines(x, 0.012), lines(uv.y / 0.2, 0.024));
        float k = 0.9 + 0.14 * hash(vec2(floor(x), row));
        return albedo * k * (0.92 + 0.16 * noise(uv * 38.0)) * (1.0 - 0.3 * joint);
    }
    if (v_look == TIN) {
        // Ribs every 8 cm, down the slope or up the wall, and some rust.
        float along = abs(n.y) > 0.3 ? p.z : (abs(n.x) > abs(n.z) ? p.z : p.x);
        float rib = 0.5 + 0.5 * sin(along * 78.54);
        float w = clamp(fwidth(along) * 14.0, 0.0, 1.0);
        float rust = smoothstep(0.62, 0.85, fbm(uv * 1.3 + 4.0));
        return mix(albedo, vec3(0.22, 0.09, 0.04), 0.45 * rust) * mix(0.68 + 0.44 * rib, 0.9, w);
    }
    if (v_look == GRAVEL) {
        float stones = noise(uv * 26.0);
        float fine = clamp(1.0 - 9.0 * fwidth(uv.x), 0.0, 1.0);
        float c = 0.78 + 0.42 * fbm(uv * 0.9);
        return albedo * c * mix(1.0, 0.72 + 0.5 * stones + 0.25 * step(0.8, stones), fine);
    }
    if (v_look == METAL) {
        return albedo * (0.93 + 0.12 * noise(uv * vec2(3.0, 9.0)));
    }
    if (v_look == FABRIC) {
        float fine = clamp(1.0 - 60.0 * fwidth(uv.x), 0.0, 1.0);
        float weave = sin(uv.x * 700.0) * sin(uv.y * 700.0);
        return albedo * (0.9 + 0.16 * noise(uv * 11.0) + 0.12 * weave * fine);
    }
    if (v_look == TIMBER) {
        return albedo * (0.86 + 0.2 * noise(vec2(uv.x * 9.0, uv.y * 9.0)) + 0.08 * noise(uv * 41.0));
    }
    if (v_look == DUFF) {
        // Needles gone brown, with pale leaves and twigs lying on them.
        float fine = clamp(1.0 - 9.0 * fwidth(uv.x), 0.0, 1.0);
        float litter = noise(uv * 17.0);
        vec3 c = albedo * (0.7 + 0.55 * fbm(uv * 0.45));
        c = mix(c, c * vec3(1.35, 1.28, 1.05), fine * step(0.74, litter));
        return c * mix(1.0, 0.78 + 0.44 * noise(uv * 43.0), fine);
    }
    if (v_look == BARK) {
        // Deep furrows up and down the trunk.
        float fine = clamp(1.0 - 16.0 * fwidth(uv.x), 0.0, 1.0);
        float ridge = noise(vec2(uv.x * 17.0, uv.y * 0.9 + 3.0));
        float band = 0.88 + 0.24 * noise(vec2(uv.x * 2.5, uv.y * 0.35));
        return albedo * band * mix(0.86, 0.5 + 0.8 * ridge, fine);
    }
    if (v_look == NEEDLES) {
        float sprays = fbm(p.xz * 1.6 + p.y * 0.9);
        float fine = clamp(1.0 - 4.0 * fwidth(p.x), 0.0, 1.0);
        return albedo * (0.62 + 0.7 * sprays) * mix(1.0, 0.8 + 0.4 * noise(p.xz * 7.0 + p.y * 5.0), fine);
    }
    if (v_look == ASPHALT) {
        float fine = clamp(1.0 - 9.0 * fwidth(uv.x), 0.0, 1.0);
        return albedo * (0.88 + 0.24 * fbm(uv * 0.7)) * mix(1.0, 0.86 + 0.28 * noise(uv * 31.0), fine);
    }
    if (v_look == FROND) {
        return albedo * (0.78 + 0.44 * noise(p.xz * 11.0 + p.y * 7.0));
    }
    if (v_look == SLAB) {
        // Trowelled, stained, a joint every 3 m.
        float joint = max(lines(uv.x / 3.0 + 0.5, 0.0015), lines(uv.y / 3.0, 0.0015));
        float stain = smoothstep(0.55, 0.8, fbm(uv * 0.8 + 11.0));
        return albedo * (0.9 + 0.2 * fbm(uv * 2.2)) * (1.0 - 0.22 * stain) * (1.0 - 0.45 * joint);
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
    if (v_world.y > u_item.z) {
        discard;
    }
    vec3 n = normalize(v_normal);
    vec3 albedo = detail(v_albedo, v_world, n);
    float sun = max(dot(n, u_sun.xyz), 0.0) * v_day.y;
    float ao = 1.0;
    // Rover's shadow and the dark under it, on the world (not on itself).
    float h = u_shadow_pos.y - v_world.y;
    if (u_item.y < 0.5 && u_shadow_pos.w > 0.0 && h > 0.0) {
        vec2 lit = v_world.xz + u_sun.xz * (h / max(u_sun.y, 0.2));
        sun *= 1.0 - 0.85 * footprint(lit, 0.05 + 0.12 * h) * (1.0 - smoothstep(0.6, 2.0, h));
        ao = 1.0 - 0.6 * footprint(v_world.xz, 0.18) * (1.0 - smoothstep(0.3, 1.0, h));
    }
    vec3 sky = mix(u_ground.rgb, u_zenith.rgb, 0.5 * n.y + 0.5) * u_zenith.w;
    vec3 c = albedo * (u_sun_color.rgb * sun + (sky * v_day.x + v_lamps) * ao);
    // Metal and glaze catch what light is about.
    if (v_look == METAL) {
        vec3 e = normalize(-v_rel);
        float edge = pow(1.0 - max(dot(n, e), 0.0), 4.0);
        vec3 half_way = normalize(e + u_sun.xyz);
        float glint = pow(max(dot(n, half_way), 0.0), 60.0) * v_day.y;
        c += 0.35 * edge * (u_horizon.rgb * v_day.x + v_lamps) + 0.5 * glint * u_sun_color.rgb;
    }
    if (v_look == GLOW) {
        c = albedo * 3.2;
    }
    // Thin close by, then closing in: the square of the distance.
    float far = u_horizon.w * length(v_rel);
    float f = 1.0 - exp(-far * far);
    c = mix(c, u_horizon.rgb, f);
    o_color = vec4(tonemap(c), 1.0);
}
