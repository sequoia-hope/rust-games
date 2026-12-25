in vec3 v_world;
in vec3 v_rel;
in vec3 v_normal;
in vec3 v_albedo;
in vec2 v_st;
flat in int v_look;

out vec4 o_color;

// The looks (`mesh::Look`).
#define PLAIN 0
#define SNOW 1
#define ROCK 2
#define BRIGHT 3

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

// How much of a rider's shadow falls on this point of the snow: the rider
// is a ball `u_blob.w` across, the sun throws it along the ground, and it
// softens and fades with the rider's height.
float shadow(vec4 blob) {
    float h = blob.y - v_world.y;
    if (blob.w <= 0.0 || h < -0.5) {
        return 0.0;
    }
    vec2 at = blob.xz - u_sun.xz * (max(h, 0.0) / max(u_sun.y, 0.3));
    float d = length(v_world.xz - at);
    float soft = 0.25 + 0.12 * h;
    return (1.0 - smoothstep(blob.w - soft, blob.w + soft, d)) * (1.0 - smoothstep(6.0, 25.0, h));
}

void main() {
    vec3 n = normalize(v_normal);
    vec3 albedo = v_albedo;
    float dist = length(v_rel);
    float lit = 1.0;
    float glint = 0.0;
    if (v_look == SNOW) {
        // Corduroy where it is groomed, and the wind's ripples everywhere:
        // what the eye reads speed from. Both fade before they would
        // shimmer.
        float across = v_st.x / 0.24;
        float fine = 1.0 - smoothstep(0.15, 0.5, fwidth(across));
        float cord = 0.5 + 0.5 * sin(across * 6.2832);
        float ripple = noise(v_world.xz * 0.9) * 0.6 + noise(v_world.xz * 3.7) * 0.4;
        float near = 1.0 - smoothstep(40.0, 140.0, dist);
        albedo *= 1.0 - 0.13 * v_st.y * fine * cord - 0.12 * near * (ripple - 0.5);
        lit = 1.0 - 0.6 * max(shadow(u_blob[0]), shadow(u_blob[1]));
        // Crystals catching the sun: a point here and there, coming and
        // going as the eye moves, and only up close.
        vec2 g = v_world.xz * 55.0;
        vec2 cell = floor(g);
        float h = hash(cell);
        float turn = fract(h * 41.0 + dot(normalize(v_rel), vec3(3.1, 1.7, 2.3)) * 9.0);
        float dot_ = 1.0 - smoothstep(0.1, 0.32, length(fract(g) - 0.5));
        glint = step(0.96, h) * smoothstep(0.75, 1.0, turn) * dot_
            * (1.0 - smoothstep(3.0, 14.0, dist));
    } else if (v_look == ROCK) {
        albedo *= 0.72 + 0.56 * noise(v_world.xz * 0.11 + v_world.y * 0.07);
    }
    vec3 c;
    if (v_look == BRIGHT) {
        c = albedo * 1.25;
    } else {
        // The sun wraps a little round the snow's shoulders, and what
        // faces away from it is lit by the sky's blue.
        float sun = max((dot(n, u_sun.xyz) + 0.2) / 1.2, 0.0);
        vec3 skylight = u_ambient.rgb * u_sky_top.w * (0.7 + 0.3 * n.y);
        c = albedo * (u_sun_color.rgb * (u_sun.w * sun * lit) + skylight);
        c += u_sun_color.rgb * glint * lit * u_sun.w;
    }
    o_color = vec4(tonemap(fogged(c, v_rel)), 1.0);
}
