layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec4 a_color;      // sRGB albedo; a: the look

VARYING(0) out vec3 v_world;
VARYING(1) out vec3 v_rel;                   // from the eye
VARYING(2) out vec3 v_normal;
VARYING(3) out vec3 v_albedo;
VARYING(4) flat out int v_look;

// The looks that move (`mesh::Look`).
#define LEAF 9
#define RAIN 10
#define MOTE 11

// The way the wind blows, and its strength (0 calm, 1 a storm).
const vec2 WIND = vec2(0.8, 0.35);

float vhash(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

void main() {
    int look = int(a_color.a * 255.0 + 0.5);
    vec4 w = u_model * vec4(a_pos, 1.0);
    vec3 n = mat3(u_model) * a_normal;
    float t = u_params.z;
    float wind = u_ground.w;
    if (look == LEAF) {
        // A slow lean with the gusts and a quick flutter across them, by
        // the weight in the normal's length; each place in its own time.
        float k = max(length(a_normal) - 1.0, 0.0);
        float ph = w.x * 0.31 + w.z * 0.23;
        float slow = sin(t * (0.7 + 0.6 * wind) + ph);
        float fast = sin(t * (2.3 + 2.4 * wind) + ph * 3.7 + w.y * 1.3);
        vec2 push = WIND * (slow * (0.22 + 0.5 * wind) + 0.7 * wind)
            + vec2(-WIND.y, WIND.x) * fast * (0.07 + 0.22 * wind);
        w.xz += push * k;
        w.y += fast * k * (0.03 + 0.1 * wind);
    } else if (look == RAIN || look == MOTE) {
        vec3 c = w.xyz;
        vec3 off = a_normal;
        float h = vhash(a_pos.xz);
        vec3 box = vec3(16.0, 10.0, 16.0);
        if (look == RAIN) {
            float fall = 10.0 + 5.0 * h;
            vec2 blown = WIND * (1.0 + 4.0 * wind);
            c.y -= fall * t;
            c.xz += blown * t;
            off.xz += blown / fall * a_normal.y;
        } else {
            box = vec3(14.0, 4.0, 14.0);
            c += 0.6 * vec3(sin(t * 0.31 + h * 40.0), 0.5 * sin(t * 0.23 + h * 17.0),
                            cos(t * 0.27 + h * 29.0));
            c.xz += WIND * t * (0.12 + wind);
            off *= 0.55 + 0.45 * sin(t * 1.7 + h * 50.0);
        }
        // Wrapped round the eye: there is always weather where you are.
        vec3 eye = u_eye[VIEW].xyz;
        c = eye + mod(c - eye + 0.5 * box, box) - 0.5 * box;
        w = vec4(c + off, 1.0);
        n = vec3(0.0, 1.0, 0.0);
    }
    v_world = w.xyz;
    v_rel = w.xyz - u_eye[VIEW].xyz;
    v_normal = n;
    v_albedo = pow(a_color.rgb, vec3(2.2));
    v_look = look;
    gl_Position = u_vp[VIEW] * w;
}
