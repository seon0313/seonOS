#version 100

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif
uniform float alpha;
varying vec2 v_coords;

// 창 본문을 창 틀(타이틀바 포함)의 둥근 모서리로 자른다. 모두 화면 픽셀 단위
uniform vec2 origin;  // 이 표면의 왼쪽 위 (창 틀 기준)
uniform vec2 dst;     // 이 표면의 크기
uniform vec2 frame;   // 창 틀 크기
uniform float radius;

void main() {
    vec4 color = texture2D(tex, v_coords);
#if defined(NO_ALPHA)
    color = vec4(color.rgb, 1.0);
#endif
    vec2 p = origin + v_coords * dst;
    vec2 q = abs(p - frame * 0.5) - (frame * 0.5 - radius);
    // 모서리 사분원 안에서만 자른다 (그 밖은 그대로)
    float mask = (q.x > 0.0 && q.y > 0.0) ? clamp(radius - length(q) + 0.5, 0.0, 1.0) : 1.0;
    gl_FragColor = color * alpha * mask;
}
