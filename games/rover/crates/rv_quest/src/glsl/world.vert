layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec4 a_color;      // sRGB albedo; a: the look

uniform mat4 u_model;

out vec3 v_world;
out vec3 v_rel;                              // from the eye
out vec3 v_normal;
out vec3 v_albedo;
flat out int v_look;

void main() {
    vec4 w = u_model * vec4(a_pos, 1.0);
    v_world = w.xyz;
    v_rel = w.xyz - u_eye[VIEW].xyz;
    v_normal = mat3(u_model) * a_normal;
    v_albedo = pow(a_color.rgb, vec3(2.2));
    v_look = int(a_color.a * 255.0 + 0.5);
    gl_Position = u_vp[VIEW] * w;
}
