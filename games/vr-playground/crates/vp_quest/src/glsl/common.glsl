// What every program shares: the frame's uniforms and the tone curve.
// Metres, world axes; +Y up. The output is premultiplied: its alpha is how
// much of the virtual room covers the real one (passthrough) under it.
//
// One source for GLES 3.0 and for Vulkan (`pk_xr::vulkan::shader`), which
// defines VULKAN: there the block has a place, what one thing drawn is
// told is a push constant, and what passes between the stages is numbered.
#ifdef VULKAN
#define FRAME_LAYOUT layout(std140, set = 0, binding = 0)
#else
#define FRAME_LAYOUT layout(std140)
#define VARYING(n)
#endif

FRAME_LAYOUT uniform Frame {
    highp mat4 u_vp[2];         // world to clip, each eye
    highp mat4 u_inv_vp[2];
    highp vec4 u_eye[2];        // each eye's position
    highp vec4 u_sun;           // toward the sun
    highp vec4 u_sun_color;     // w: exposure
    highp vec4 u_zenith;        // the sky overhead
    highp vec4 u_horizon;       // and at the horizon, the fog's colour; w: fog density
    highp vec4 u_ground;        // the light bounced up from the ground
    highp vec4 u_params;        // x: the room's fade (1 gone); y: passthrough shown; z: seconds; w: blink (1 dark)
    highp vec4 u_blobs[8];      // soft shadows: xyz centre, w radius (0: none)
};

// What one thing drawn is told (the world's programs).
#ifdef VULKAN
layout(push_constant) uniform Item {
    highp mat4 u_model;
    highp vec3 u_color;         // multiplies the albedo (linear)
    highp float u_keep;         // 1: stays when the room fades (the orb, hands)
    highp vec4 u_tint;          // rgb: light added (highlights); a: opacity
};
#else
uniform highp mat4 u_model;
uniform highp vec3 u_color;
uniform highp float u_keep;
uniform highp vec4 u_tint;
#endif

// Narkowicz's fit of ACES.
vec3 tonemap(vec3 x) {
    x *= u_sun_color.w;
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
