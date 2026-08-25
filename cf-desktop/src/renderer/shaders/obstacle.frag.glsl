#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 fragColor;
uniform sampler2D u_obsTex;
uniform vec2 u_gridSize;
void main() {
    vec2 cellSize = 1.0 / u_gridSize;
    // Data is stored Y-UP: row 0 = bottom wall.  With UNPACK_FLIP_Y_WEBGL=false
    // (set in ObstaclePass.uploadObstacle), texture v=0 = data row 0.  Use v_uv.y
    // directly so the bottom wall renders at the screen bottom (matching the
    // contour pass and Python's imshow(origin='lower')).
    vec2 cell = (floor(vec2(v_uv.x, v_uv.y) * u_gridSize) + 0.5) * cellSize;
    float obs = texture(u_obsTex, cell).r;
    // Smooth edge: fade alpha near the obstacle boundary instead of hard discard.
    // With LINEAR texture filtering, sub-texel samples produce interpolated values
    // that smoothstep maps to a soft alpha gradient at obstacle edges.
    float edge = smoothstep(0.35, 0.65, obs);
    if (edge < 0.02) discard;
    float obsL = texture(u_obsTex, cell + vec2(-cellSize.x, 0.0)).r;
    float obsR = texture(u_obsTex, cell + vec2( cellSize.x, 0.0)).r;
    float obsD = texture(u_obsTex, cell + vec2(0.0, -cellSize.y)).r;
    float obsU = texture(u_obsTex, cell + vec2(0.0,  cellSize.y)).r;
    bool isBoundary = (obsL < 0.5 || obsR < 0.5 || obsD < 0.5 || obsU < 0.5);
    fragColor = isBoundary ? vec4(0.3, 0.8, 1.0, 0.8 * edge) : vec4(0.15, 0.16, 0.2, 0.9 * edge);
}
