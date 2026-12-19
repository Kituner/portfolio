// ブルームの拡大パス: 1 つ小さい画像を 3x3 のテントフィルタでぼかしながら読み、
// 縦横 2 倍の画像に足す (加算で合成)。小さい画像から順に足していくと、
// 狭いにじみから広いにじみまでが重なったブルームになる。
// push constant は BloomPushConstants (vulkan/backend/pipeline/bloom_pipeline.hpp) と同じレイアウト。
Shader "Post/BloomUpsample" {
    Pass {
        Cull Off
        Blend One One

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
            uint karisAverage;    // 使わない
        } settings;
        layout(set = 0, binding = 0) uniform sampler2D source;
        layout(location = 0) out vec4 outColor;

        void main() {
            vec2 uv = gl_FragCoord.xy * settings.targetTexelSize;
            vec2 texel = 1.0 / vec2(textureSize(source, 0));
            // 1 2 1
            // 2 4 2  / 16
            // 1 2 1
            vec3 sum = texture(source, uv).rgb * 4.0;
            sum += (texture(source, uv + vec2(-texel.x, 0)).rgb +
                    texture(source, uv + vec2(texel.x, 0)).rgb +
                    texture(source, uv + vec2(0, -texel.y)).rgb +
                    texture(source, uv + vec2(0, texel.y)).rgb) * 2.0;
            sum += texture(source, uv + vec2(-texel.x, -texel.y)).rgb +
                   texture(source, uv + vec2(texel.x, -texel.y)).rgb +
                   texture(source, uv + vec2(-texel.x, texel.y)).rgb +
                   texture(source, uv + vec2(texel.x, texel.y)).rgb;
            outColor = vec4(sum / 16.0, 1.0);
        }
        #endif
        ENDGLSL
    }
}
