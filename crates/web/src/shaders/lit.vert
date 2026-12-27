#version 300 es
precision highp float;

layout(location = 0) in vec3 aPos;
layout(location = 1) in vec4 aNormal;
layout(location = 2) in vec4 aColor; // a = surface tag / 255

uniform mat4 uViewProj;
uniform mat4 uModel;
uniform mat3 uNormalMat;

centroid out vec3 vPos;
out vec3 vNormal;
out vec4 vColor;

void main() {
    vec4 p = uModel * vec4(aPos, 1.0);
    vPos = p.xyz;
    vNormal = uNormalMat * aNormal.xyz;
    vColor = aColor;
    gl_Position = uViewProj * p;
}
