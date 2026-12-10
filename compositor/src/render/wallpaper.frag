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

// design/desktop.html 의 body 배경과 같은 식:
//   radial-gradient(rx ry at x y, color 0%, transparent stop) 3개 + 바탕색
uniform vec3 base;
uniform vec4 blob0; uniform vec4 color0;  // (중심 x, y, 반경 x, y) 화면 비율, 색(rgb + 끝 지점)
uniform vec4 blob1; uniform vec4 color1;
uniform vec4 blob2; uniform vec4 color2;

// 바탕 위에 그라데이션 하나를 덮는다 (CSS: 색 → 투명, 끝 지점 이후는 투명)
vec3 layer(vec3 under, vec4 blob, vec4 color) {
    float d = length((v_coords - blob.xy) / blob.zw);
    float a = clamp(1.0 - d / color.a, 0.0, 1.0);
    return mix(under, color.rgb, a);
}

void main() {
    vec3 c = base;
    // CSS 는 먼저 쓴 것이 위: 뒤에서부터 덮는다
    c = layer(c, blob2, color2);
    c = layer(c, blob1, color1);
    c = layer(c, blob0, color0);
    // 8비트 띠 줄이기 (아주 약한 디더)
    float n = fract(sin(dot(mod(gl_FragCoord.xy, 64.0), vec2(12.9898, 78.233))) * 43758.5453);
    c += (n - 0.5) / 255.0;
    gl_FragColor = vec4(c, 1.0) * alpha;
}
