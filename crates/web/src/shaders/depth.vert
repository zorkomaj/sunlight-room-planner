#version 300 es
precision highp float;
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec4 aNormal;
uniform mat4 uViewProj;
uniform mat4 uModel;
uniform vec3 uSunDir;
uniform float uPush; // clip units
void main() {
    gl_Position = uViewProj * (uModel * vec4(aPos, 1.0));
    // Walls facing away from the sun are never lit, so they can move toward it without shading
    // themselves. That closes the seams where the bias would let light in along room corners.
    if (dot(aNormal.xyz, uSunDir) < 0.0) {
        gl_Position.z -= uPush;
    }
}
