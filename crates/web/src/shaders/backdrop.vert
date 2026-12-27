#version 300 es
precision highp float;

uniform mat4 uUnproject;
uniform vec3 uEye;
out vec3 vRay;

// One triangle over the whole view.
void main() {
    vec2 p = vec2(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0);
    vec4 far = uUnproject * vec4(p, 1.0, 1.0);
    vRay = far.xyz / far.w - uEye;
    gl_Position = vec4(p, 0.0, 1.0);
}
