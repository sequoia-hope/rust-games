VARYING(0) in vec3 v_dir;
layout(location = 0) out vec4 o_color;

void main() {
    vec3 d = normalize(v_dir);
    float up = max(d.y, 0.0);
    vec3 c = mix(u_horizon.rgb, u_zenith.rgb, sqrt(up));
    float s = max(dot(d, u_sun.xyz), 0.0);
    c += u_sun_color.rgb * (8.0 * pow(s, 900.0) + 0.06 * pow(s, 10.0));
    float a = 1.0 - u_params.x;
    o_color = vec4(tonemap(c) * a * (1.0 - u_params.w), a);
}
