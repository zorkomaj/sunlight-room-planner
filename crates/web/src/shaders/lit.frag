// Shared by both shadow modes. The code placed before this defines
//   float sunVisible(vec3 p, vec3 n)   1 = the sun reaches p, 0 = blocked
// and the uniform uSunDir (unit vector toward the sun).

centroid in vec3 vPos;
in vec3 vNormal;
in vec4 vColor;

uniform vec3 uEye;
uniform vec3 uSunColor;  // black when the sun is down
uniform float uAmbient;
uniform vec3 uTint;
uniform vec4 uHighlight; // rgb = colour, a = strength
uniform sampler2D uHeat;
uniform vec4 uHeatRect;  // origin xz, 1 / size xz
uniform bool uHeatOn;

out vec4 outColor;

// Coverage of grid lines `spacing` apart, about a pixel wide; fades out before it can shimmer.
float gridLines(vec2 p, float spacing, vec2 width) {
    vec2 away = abs(fract(p / spacing + 0.5) - 0.5) * spacing;
    vec2 cover = clamp(1.0 - away / width, 0.0, 1.0) * clamp(1.5 - width * (6.0 / spacing), 0.0, 1.0);
    return max(cover.x, cover.y);
}

void main() {
    // Derivatives first: they need uniform control flow.
    vec2 width = max(fwidth(vPos.xz), vec2(1.0e-5));
    int tag = int(vColor.a * 255.0 + 0.5);
    vec3 n = normalize(vNormal);
    if (dot(n, uEye - vPos) < 0.0) {
        n = -n;
    }
    float facing = dot(n, uSunDir);
    float sun = 0.0;
    if (facing > 0.0 && uSunColor.r > 0.0) {
        sun = facing * sunVisible(vPos, n);
    }

    // The floor as pale oak, so that the room sits well on the paper around it.
    vec3 tone = tag == 0 ? vec3(1.15, 1.25, 1.34) : vec3(1.0);
    vec3 albedo = pow(vColor.rgb * uTint * tone, vec3(2.2));
    vec3 sky = mix(vec3(0.31, 0.29, 0.28), vec3(0.42, 0.46, 0.52), 0.5 + 0.5 * n.y);
    // Walls (1) and ceiling (2) get a warmer, lighter fill, as if lit by the room itself.
    if (tag == 1 || tag == 2) {
        sky = tag == 1 ? vec3(0.68, 0.655, 0.60) : vec3(0.72, 0.70, 0.65);
    }
    // A little side light, so that neighbouring walls do not merge.
    sky *= 1.0 + 0.10 * n.x + 0.05 * n.z;
    vec3 light = sky * uAmbient + uSunColor * sun;
    vec3 color = pow(min(albedo * light, vec3(1.0)), vec3(1.0 / 2.2));

    float heated = 0.0;
    if (uHeatOn && tag == 0) {
        // textureLod: no derivatives after non-uniform control flow.
        vec4 heat = textureLod(uHeat, (vPos.xz - uHeatRect.xy) * uHeatRect.zw, 0.0);
        if (heat.a > 0.0) {
            // Nearly unlit so that the colours stay readable against the legend.
            color = heat.rgb / heat.a * (sun > 0.0 ? 1.0 : 0.92);
            heated = 1.0;
        }
    }
    if (tag == 0) {
        float metre = gridLines(vPos.xz, 1.0, width);
        float half_metre = gridLines(vPos.xz, 0.5, width);
        color *= 1.0 - max(0.17 * metre, 0.08 * half_metre) * (1.0 - 0.7 * heated);
    }
    outColor = vec4(mix(color, uHighlight.rgb, uHighlight.a), 1.0);
}
