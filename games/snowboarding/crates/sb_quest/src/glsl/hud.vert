layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec4 a_color;      // sRGB, and how solid

out vec2 v_uv;
out vec4 v_color;

void main() {
    v_uv = a_uv;
    v_color = vec4(pow(a_color.rgb, vec3(2.2)), a_color.a);
    gl_Position = u_vp[VIEW] * vec4(a_pos, 1.0);
}
