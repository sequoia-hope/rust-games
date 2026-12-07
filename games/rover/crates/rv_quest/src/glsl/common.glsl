// What both programs share: the frame's uniforms and the tone curve.
// Metres, world axes; +Y up.
layout(std140) uniform Frame {
    highp mat4 u_vp[2];         // world to clip, each eye
    highp mat4 u_inv_vp[2];
    highp vec4 u_eye[2];        // each eye's position
    highp vec4 u_sun;           // toward the sun
    highp vec4 u_sun_color;     // w: exposure
    highp vec4 u_zenith;        // the sky overhead
    highp vec4 u_horizon;       // and at the horizon, the fog's colour; w: fog density
    highp vec4 u_ground;        // the light bounced up from the ground
    highp vec4 u_shadow_pos;    // Rover's chassis; w: 1 to cast its shadow
    highp vec4 u_shadow_dims;   // xy: its flat forward (x, z); z, w: half length, width
};

// Narkowicz's fit of ACES.
vec3 tonemap(vec3 x) {
    x *= u_sun_color.w;
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
