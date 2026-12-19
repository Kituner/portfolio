// ブルームの縮小パス: 1 つ大きい画像 (最初は HDR の画像) を読み、縦横半分の画像に書く。
// 13 点を重み付きで平均して、縮小でちらつかないようにぼかす
// (Jimenez, "Next Generation Post Processing in Call of Duty: Advanced Warfare", 2014)。
// push constant は BloomPushConstants (vulkan/backend/pipeline/bloom_pipeline.hpp) と同じレイアウト。
Shader "Post/BloomDownsample" {
    Pass {
        Cull Off
        Blend Off

        GLSLPROGRAM
        #ifdef VERTEX
        void main() {
            // 頂点 0, 1, 2 → (-1,-1), (3,-1), (-1,3)。描画先 (-1〜1) をはみ出して覆う。
            vec2 position = vec2((gl_VertexIndex << 1) & 2, gl_VertexIndex & 2) * 2.0 - 1.0;
            gl_Position = vec4(position, 0.0, 1.0);
        }
        #endif

        #ifdef FRAGMENT
        layout(push_constant) uniform BloomPushConstants {
            vec2 targetTexelSize; // 書く画像の 1 画素の大きさ (UV)
            uint karisAverage;    // 1 なら明るい画素を弱める (最初の縮小だけ)
        } settings;
        layout(set = 0, binding = 0) uniform sampler2D source;
        layout(location = 0) out vec4 outColor;

        vec3 Fetch(vec2 uv, vec2 offset, vec2 texel) {
            return max(texture(source, uv + offset * texel).rgb, vec3(0.0));
        }

        float Luma(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

        void main() {
            vec2 uv = gl_FragCoord.xy * settings.targetTexelSize;
            vec2 texel = 1.0 / vec2(textureSize(source, 0));
            // a . b . c
            // . j . k .
            // d . e . f
            // . l . m .
            // g . h . i
            vec3 a = Fetch(uv, vec2(-2, 2), texel), b = Fetch(uv, vec2(0, 2), texel);
            vec3 c = Fetch(uv, vec2(2, 2), texel), d = Fetch(uv, vec2(-2, 0), texel);
            vec3 e = Fetch(uv, vec2(0, 0), texel), f = Fetch(uv, vec2(2, 0), texel);
            vec3 g = Fetch(uv, vec2(-2, -2), texel), h = Fetch(uv, vec2(0, -2), texel);
            vec3 i = Fetch(uv, vec2(2, -2), texel), j = Fetch(uv, vec2(-1, 1), texel);
            vec3 k = Fetch(uv, vec2(1, 1), texel), l = Fetch(uv, vec2(-1, -1), texel);
            vec3 m = Fetch(uv, vec2(1, -1), texel);

            // 4 点ずつの 5 つのまとまり。真ん中 (j k l m) を 0.5、残りを 0.125 で混ぜる。
            vec3 groups[5] = vec3[](
                (j + k + l + m) * 0.25,
                (a + b + d + e) * 0.25, (b + c + e + f) * 0.25,
                (d + e + g + h) * 0.25, (e + f + h + i) * 0.25);
            float weights[5] = float[](0.5, 0.125, 0.125, 0.125, 0.125);
            if (settings.karisAverage != 0u) {
                // 明るいまとまりほど軽くする (Karis の平均)。ハイライトのような小さく非常に明るい
                // 画素が、縮小のたびに出たり消えたりしてブルームがちらつくのを防ぐ。
                for (int n = 0; n < 5; ++n) {
                    weights[n] /= 1.0 + Luma(groups[n]);
                }
            }
            vec3 sum = vec3(0.0);
            float total = 0.0;
            for (int n = 0; n < 5; ++n) {
                sum += groups[n] * weights[n];
                total += weights[n];
            }
            outColor = vec4(sum / total, 1.0);
        }
        #endif
        ENDGLSL
    }
}
