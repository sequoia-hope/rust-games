VARYING(0) out vec3 v_dir;

void main() {
    // One triangle over the whole view.
    vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2)) * 2.0 - 1.0;
    vec4 w = u_inv_vp[VIEW] * vec4(p, 0.0, 1.0);
    v_dir = w.xyz / w.w - u_eye[VIEW].xyz;
    gl_Position = vec4(p, 1.0, 1.0);
}
