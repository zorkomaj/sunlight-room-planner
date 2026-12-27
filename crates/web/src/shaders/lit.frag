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

void main() {
    vec3 n = normalize(vNormal);
    if (dot(n, uEye - vPos) < 0.0) {
        n = -n;
    }
    float facing = dot(n, uSunDir);
    float sun = 0.0;
    if (facing > 0.0 && uSunColor.r > 0.0) {
        sun = facing * sunVisible(vPos, n);
    }

    vec3 albedo = pow(vColor.rgb * uTint, vec3(2.2));
    vec3 sky = mix(vec3(0.31, 0.29, 0.28), vec3(0.42, 0.46, 0.52), 0.5 + 0.5 * n.y);
    // A little side light, so that neighbouring walls do not merge.
    sky *= 1.0 + 0.10 * n.x + 0.05 * n.z;
    vec3 light = sky * uAmbient + uSunColor * sun;
    vec3 color = pow(min(albedo * light, vec3(1.0)), vec3(1.0 / 2.2));

    if (uHeatOn && int(vColor.a * 255.0 + 0.5) == 0) {
        // textureLod: no derivatives after non-uniform control flow.
        vec4 heat = textureLod(uHeat, (vPos.xz - uHeatRect.xy) * uHeatRect.zw, 0.0);
        if (heat.a > 0.0) {
            // Nearly unlit so that the colours stay readable against the legend.
            color = heat.rgb / heat.a * (sun > 0.0 ? 1.0 : 0.92);
        }
    }
    outColor = vec4(mix(color, uHighlight.rgb, uHighlight.a), 1.0);
}
