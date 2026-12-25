layout(location = 0) in vec3 a_seed;       // 0 .. 1 each way

out float v_alpha;

// Flakes fill a box that is always round the eyes: each falls and drifts
// on its own, and one that leaves a side comes in at the other.
const float BOX = 26.0;

void main() {
    vec3 mid = 0.5 * (u_eye[0].xyz + u_eye[1].xyz);
    float t = u_fog.w;
    vec3 p = a_seed * BOX + vec3(
        1.4 * t + 0.35 * sin(t * 0.9 + a_seed.y * 40.0),
        -(1.6 + 1.2 * a_seed.x) * t,
        0.5 * t + 0.35 * cos(t * 0.7 + a_seed.z * 40.0));
    vec3 rel = mod(p - mid, BOX) - 0.5 * BOX;
    vec3 w = mid + rel;
    gl_Position = u_vp[VIEW] * vec4(w, 1.0);
    float d = length(w - u_eye[VIEW].xyz);
    gl_PointSize = clamp(0.045 * u_misc.y / max(d, 0.2), 1.0, 20.0);
    v_alpha = (1.0 - smoothstep(0.36 * BOX, 0.5 * BOX, length(rel))) * smoothstep(0.4, 1.2, d);
}
