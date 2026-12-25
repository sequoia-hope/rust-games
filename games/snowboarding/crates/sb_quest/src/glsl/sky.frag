in vec3 v_dir;
out vec4 o_color;

void main() {
    o_color = vec4(clamp(sky(normalize(v_dir)), 0.0, 1.0), 1.0);
}
