layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec4 a_color;      // sRGB albedo; a: the look

layout(location = 3) in vec4 a_lamps;      // baked: the lamps' light, the sky (door shut)
layout(location = 4) in vec2 a_sky;        // the sky with the door open, the sun

uniform mat4 u_model;
uniform vec4 u_lamps;                        // a moving thing's: the lamps' light, the sky
uniform vec4 u_item;                         // the sun on it; 1: it moves; its top; the door

out vec3 v_world;
out vec3 v_rel;                              // from the eye
out vec3 v_normal;
out vec3 v_albedo;
out vec3 v_lamps;
out vec2 v_day;                              // how much of the sky, of the sun
flat out int v_look;

void main() {
    vec4 w = u_model * vec4(a_pos, 1.0);
    v_world = w.xyz;
    v_rel = w.xyz - u_eye[VIEW].xyz;
    v_normal = mat3(u_model) * a_normal;
    v_albedo = pow(a_color.rgb, vec3(2.2));
    v_look = int(a_color.a * 255.0 + 0.5);
    // `Light::decode`: squares of the bytes.
    v_lamps = mix(a_lamps.rgb * a_lamps.rgb * 4.0, u_lamps.rgb, u_item.y);
    float sky = mix(a_lamps.a * a_lamps.a, a_sky.x * a_sky.x, u_item.w);
    v_day = mix(vec2(sky, a_sky.y * a_sky.y), vec2(u_lamps.a, u_item.x), u_item.y);
    gl_Position = u_vp[VIEW] * w;
}
