in vec2 v_uv;
in vec4 v_color;

uniform sampler2D u_atlas;

out vec4 o_color;

void main() {
    float a = texture(u_atlas, v_uv).r * v_color.a;
    o_color = vec4(v_color.rgb * a, a);
}
