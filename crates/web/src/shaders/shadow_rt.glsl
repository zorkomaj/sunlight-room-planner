float sunVisible(vec3 p, vec3 n) {
    return sceneOccluded(p + n * 1.0e-3, uSunDir, 1.0e4) ? 0.0 : 1.0;
}
