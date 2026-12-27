#version 100

//_DEFINES_

#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform sampler2D tex; // 이미 흐려진 장면
uniform float alpha;
varying vec2 v_coords;

uniform vec2 texel;    // 텍스처 한 칸
uniform vec4 area;     // 이 조각의 텍스처 좌표 (x, y, w, h)
uniform vec2 size;     // 이 조각의 화면 픽셀 크기
uniform vec4 rect;     // 판 (x, y, w, h), 조각 안 화면 픽셀
uniform float radius;  // 화면 픽셀
uniform vec4 dim;      // 장면 위에 덮인 막 (확인 창 뒤)

// CSS backdrop-filter: saturate(1.7)
const float S = 1.7;

void main() {
    vec3 c = texture2D(tex, clamp(v_coords, texel * 0.5, 1.0 - texel * 0.5)).rgb;
    c = mix(c, dim.rgb, dim.a);
    float gray = dot(c, vec3(0.213, 0.715, 0.072));
    c = clamp(mix(vec3(gray), c, S), 0.0, 1.0);

    vec2 p = (v_coords - area.xy) / area.zw * size;
    // 8비트 띠 줄이기 (아주 약한 디더)
    c += (fract(52.9829189 * fract(dot(floor(p), vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0;

    vec2 half_size = rect.zw * 0.5;
    vec2 q = abs(p - rect.xy - half_size) - (half_size - radius);
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
    gl_FragColor = vec4(c, 1.0) * alpha * clamp(0.5 - d, 0.0, 1.0);
}
