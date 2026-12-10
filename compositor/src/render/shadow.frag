//_DEFINES_

// 화면 좌표(수천 px)를 다루므로 highp (mediump 는 넘쳐서 얼룩이 생긴다)
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform vec2 size;
uniform float alpha;
varying vec2 v_coords;

// 창 그림자 2겹 + 얇은 테두리 (design: --shadow-window, border 1px --hairline)
uniform vec2 area;     // 이 조각의 논리 크기
uniform vec4 rect;     // 창 틀 (x, y, w, h), 조각 안 논리 좌표
uniform float radius;
uniform vec2 offset0; uniform vec4 color0;  // (아래로 y, 번짐 blur), 색 (rgba)
uniform vec2 offset1; uniform vec4 color1;
uniform vec4 border;

// 둥근 사각형까지의 거리 (안쪽 음수)
float sdf(vec2 p) {
    vec2 half_size = rect.zw * 0.5;
    vec2 q = abs(p - rect.xy - half_size) - (half_size - radius);
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

float erf(float x) {
    float t = exp(2.4 * clamp(x, -4.0, 4.0)); // tanh 근사
    return (t - 1.0) / (t + 1.0);
}

// CSS box-shadow: 가우시안(σ = blur/2) 으로 번진 같은 모양
vec4 shadow(vec2 p, vec2 off, vec4 color) {
    float sigma = max(off.y * 0.5, 0.5);
    float a = 0.5 - 0.5 * erf(sdf(p - vec2(0.0, off.x)) / (sigma * 1.4142));
    return vec4(color.rgb, 1.0) * color.a * a;
}

vec4 over(vec4 top, vec4 under) {
    return top + under * (1.0 - top.a);
}

void main() {
    vec2 p = v_coords * area;
    float d = sdf(p);
    vec4 c = over(shadow(p, offset1, color1), shadow(p, offset0, color0));
    // 창 바로 바깥 1px 테두리
    float ring = clamp(d + 0.5, 0.0, 1.0) * clamp(1.5 - d, 0.0, 1.0);
    c = over(vec4(border.rgb, 1.0) * border.a * ring, c);
    // 창 안쪽은 비움 (CSS 처럼 그림자는 창 밖에만)
    gl_FragColor = c * clamp(d + 0.5, 0.0, 1.0) * alpha;
}
