in vec3 v_dir;
out vec4 o_color;

void main() {
    // Dark from the edge of the view inward, further in the stronger it is.
    float off = 1.0 - dot(normalize(v_dir), u_fwd[VIEW].xyz);
    float inner = mix(0.42, 0.13, u_misc.x);
    float a = smoothstep(inner, inner + 0.22, off) * min(u_misc.x * 2.5, 1.0);
    o_color = vec4(0.0, 0.0, 0.0, a);
}
