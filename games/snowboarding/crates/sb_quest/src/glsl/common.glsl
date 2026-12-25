// What every program shares: the frame's uniforms, the sky and the tone
// curve. Metres, world axes; +Y up. Colours are linear.
layout(std140) uniform Frame {
    highp mat4 u_vp[2];         // world to clip, each eye
    highp mat4 u_inv_vp[2];
    highp vec4 u_eye[2];        // each eye's position
    highp vec4 u_fwd[2];        // and the way it looks
    highp vec4 u_sun;           // toward the sun; w: its strength
    highp vec4 u_sun_color;     // w: exposure
    highp vec4 u_sky_top;       // w: the sky's own light's strength
    highp vec4 u_sky_horizon;   // w: where the fog starts (m)
    highp vec4 u_sky_below;     // w: and where it is whole
    highp vec4 u_fog;           // w: the clock (s)
    highp vec4 u_ambient;       // w: falling snow, 0 .. 1
    highp vec4 u_blob[2];       // a rider's shadow: where the rider is; w: its radius (0: none)
    highp vec4 u_misc;          // x: the vignette, 0 .. 1; y: a metre's pixels at a metre
};

// The sky along `d`: the flat game's dome.
vec3 sky(vec3 d) {
    vec3 c = d.y >= 0.0
        ? mix(u_sky_horizon.rgb, u_sky_top.rgb, pow(d.y, 0.55))
        : mix(u_sky_horizon.rgb, u_sky_below.rgb, min(-d.y * 6.0, 1.0));
    float k = max(dot(d, u_sun.xyz), 0.0);
    float k4 = k * k * k * k;
    float k24 = k4 * k4 * k4 * k4 * k4 * k4;
    c += u_sun_color.rgb * (pow(k, 400.0) * 2.5 + k24 * 0.35 + k4 * 0.08);
    return c;
}

// The fog between the eye and a point `rel` from it, over `c`.
vec3 fogged(vec3 c, vec3 rel) {
    float d = length(rel);
    float f = clamp((d - u_sky_horizon.w) / (u_sky_below.w - u_sky_horizon.w), 0.0, 1.0);
    float k = max(dot(rel / max(d, 1e-3), u_sun.xyz), 0.0);
    float k2 = k * k;
    float k18 = k2 * k2 * k2 * k2 * k2 * k2 * k2 * k2 * k2;
    return mix(c, u_fog.rgb + u_sun_color.rgb * 0.35 * k18, f);
}

// Bright snow kept under white without going grey: a soft shoulder.
vec3 tonemap(vec3 x) {
    x *= u_sun_color.w;
    return clamp(x * (1.0 + x * 0.18) / (1.0 + x), 0.0, 1.0) * 1.72;
}
