uniform highp sampler2DShadow uShadow;
uniform mat4 uLightViewProj;
uniform vec3 uShadowTexel; // x = 1 / map size, y = texel size in metres, z = depth range in metres

float sunVisible(vec3 p, vec3 n) {
    float c = clamp(dot(n, uSunDir), 0.0, 1.0);
    float s = sqrt(1.0 - c * c);
    // Moving along the normal by (kernel radius * sin) clears a flat receiver at any slope.
    p += n * uShadowTexel.y * (3.0 * s + 0.5);
    vec3 q = (uLightViewProj * vec4(p, 1.0)).xyz * 0.5 + 0.5;
    q.z -= uShadowTexel.y * (0.5 + 0.5 * min(s / max(c, 0.05), 4.0)) / uShadowTexel.z;
    float lit = 0.0;
    for (int y = -1; y <= 1; y++) {
        for (int x = -1; x <= 1; x++) {
            lit += textureLod(uShadow, vec3(q.xy + vec2(x, y) * uShadowTexel.x, q.z), 0.0);
        }
    }
    return lit / 9.0;
}
