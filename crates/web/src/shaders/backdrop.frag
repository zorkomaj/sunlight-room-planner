#version 300 es
precision highp float;

// The sheet the room stands on: a pale ground with a metre grid that runs out towards a horizon.
in vec3 vRay;
uniform vec3 uEye;
uniform vec3 uSky;
uniform vec3 uHorizon;
uniform vec3 uGround;
uniform vec3 uInk;
uniform vec3 uCenter; // xz = middle of the room, y = radius of the compass ring
out vec4 outColor;

float gridLines(vec2 p, vec2 width) {
    vec2 away = abs(fract(p + 0.5) - 0.5);
    vec2 cover = clamp(1.0 - away / width, 0.0, 1.0) * clamp(1.5 - width * 6.0, 0.0, 1.0);
    return max(cover.x, cover.y);
}

void main() {
    vec3 ray = normalize(vRay);
    float down = uEye.y > 0.0 ? min(ray.y, -1.0e-3) : -1.0;
    vec2 p = uEye.xz - ray.xz * uEye.y / down;
    vec2 width = max(fwidth(p), vec2(1.0e-5));
    vec3 color = mix(uHorizon, uSky, smoothstep(0.0, 0.7, abs(ray.y)));
    if (ray.y < 0.0 && uEye.y > 0.0) {
        float away = length(p - uCenter.xz) / uCenter.y;
        color = mix(uGround, uHorizon, smoothstep(0.8, 5.0, away));
        color = mix(color, uInk, 0.08 * gridLines(p, width) * (1.0 - smoothstep(0.7, 1.6, away)));
    }
    // Hides the steps of 8 bits in so slow a gradient.
    float noise = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
    outColor = vec4(color + (noise - 0.5) / 255.0, 1.0);
}
