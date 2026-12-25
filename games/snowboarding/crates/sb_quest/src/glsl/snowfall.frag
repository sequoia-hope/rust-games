in float v_alpha;
out vec4 o_color;

void main() {
    float r = length(gl_PointCoord - 0.5) * 2.0;
    float a = (1.0 - smoothstep(0.4, 1.0, r)) * v_alpha * 0.85;
    o_color = vec4(vec3(a), a);
}
