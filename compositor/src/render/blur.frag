#version 100

//_DEFINES_

precision mediump float;
uniform sampler2D tex;
uniform float alpha;
varying vec2 v_coords;

uniform vec2 texel;   // 텍스처 한 칸 크기
uniform vec4 rect;    // 이 조각의 텍스처 좌표 (x, y, w, h)
uniform vec2 size;    // 이 조각의 화면 픽셀 크기
uniform float radius; // 둥근 모서리 반경 (픽셀)
uniform float corner; // 모서리 곡선 지수: 2 = 원호, 클수록 부드러운 초타원 (스쿼클)

void main() {
    // 가우시안 7x7 (1/4 크기 텍스처라서 실제 화면에선 넓게 퍼진다)
    vec4 color = vec4(0.0);
    float total = 0.0;
    for (int x = -3; x <= 3; x++) {
        for (int y = -3; y <= 3; y++) {
            vec2 d = vec2(float(x), float(y));
            float w = exp(-dot(d, d) / 8.0);
            color += texture2D(tex, v_coords + d * texel * 2.0) * w;
            total += w;
        }
    }
    color /= total;

    // 모서리 밖은 투명: |x|^n + |y|^n = r^n 바깥
    vec2 p = (v_coords - rect.xy) / rect.zw * size;
    vec2 q = max(abs(p - size * 0.5) - (size * 0.5 - radius), 0.0);
    float edge = pow(pow(q.x, corner) + pow(q.y, corner), 1.0 / corner) - radius;
    float mask = clamp(0.5 - edge, 0.0, 1.0);

    gl_FragColor = vec4(color.rgb, 1.0) * alpha * mask;
}
