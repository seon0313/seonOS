#version 100

//_DEFINES_

#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform sampler2D tex;
uniform float alpha;
varying vec2 v_coords;

// 가우시안을 한 방향으로만 (가로 한 번, 세로 한 번이면 2차원 가우시안과 같다)
uniform vec2 step; // 표본 사이 간격 (텍스처 좌표). 표본 29개가 ±3σ 를 덮는다
uniform vec2 texel; // 텍스처 한 칸

void main() {
    vec4 color = vec4(0.0);
    float total = 0.0;
    for (int i = -14; i <= 14; i++) {
        float x = float(i) * 3.0 / 14.0; // σ 단위
        float w = exp(-0.5 * x * x);
        // 화면 밖은 가장자리 색으로 (안 막으면 반대쪽 끝이 비쳐 들어온다)
        vec2 at = clamp(v_coords + float(i) * step, texel * 0.5, 1.0 - texel * 0.5);
        color += texture2D(tex, at) * w;
        total += w;
    }
    gl_FragColor = color / total * alpha;
}
