#version 330 core
out vec4 frag_color;

uniform sampler2D u_tex;
uniform vec2 u_resolution;
uniform vec2 u_image_size;
uniform vec2 u_camera_pos;
uniform float u_camera_scale;
uniform float u_mirror;
uniform vec2 u_mouse;
uniform float u_fl_shadow;
uniform float u_fl_radius;
uniform float u_fl_softness;
uniform float u_time;

void main() {
    vec2 screen_px = vec2(gl_FragCoord.x, u_resolution.y - gl_FragCoord.y);
    vec2 centered = screen_px - 0.5 * u_resolution;
    centered.x *= u_mirror;
    vec2 img_px = 0.5 * u_image_size + u_camera_pos + centered / u_camera_scale;
    vec2 uv = img_px / u_image_size;

    vec3 color;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        color = vec3(0.08, 0.08, 0.09);
    } else {
        vec3 texel = texture(u_tex, uv).rgb;
        float luma = dot(texel, vec3(0.2126, 0.7152, 0.0722));
        color = vec3(luma);
    }

    if (u_fl_shadow > 0.001) {
        float dist = length(screen_px - u_mouse);
        float edge = max(u_fl_radius * u_fl_softness, 1.0);
        float spot = 1.0 - smoothstep(max(u_fl_radius - edge, 0.0), u_fl_radius + edge, dist);
        float shade = mix(1.0 - u_fl_shadow, 1.0, spot);
        color *= shade;
    }

    frag_color = vec4(color, 1.0);
}
