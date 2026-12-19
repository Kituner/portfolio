// 3D のシーンを描いた HDR の画像 (HdrTarget) にブルーム (BloomTarget) を混ぜ、
// 露出を掛けてトーンマッピングし、画面に書く。
// 画面全体を覆う三角形1枚を描く (頂点バッファなし)。
// push constant は TonemapSettings (vulkan/backend/pipeline/tonemap_pipeline.hpp) と同じレイアウト。
// 曲線の式は util/tonemap.hpp と同じ (テストはそちら)。
Shader "Post/Tonemap" {
    Pass {
        Cull Off
        Blend Off

        GLSLPROGRAM
        #ifdef VERTEX
        void main() {
            // 頂点 0, 1, 2 → (-1,-1), (3,-1), (-1,3)。画面 (-1〜1) をはみ出して覆う。
            vec2 position = vec2((gl_VertexIndex << 1) & 2, gl_VertexIndex & 2) * 2.0 - 1.0;
            gl_Position = vec4(position, 0.0, 1.0);
        }
        #endif

        #ifdef FRAGMENT
        layout(push_constant) uniform TonemapSettings {
            float exposure; // EV (+1 で 2 倍の明るさ)
            uint curve;     // 0: None, 1: Reinhard, 2: ACES, 3: Neutral (tonemap::Curve)
            float bloomStrength; // ブルームを混ぜる割合
            float bloomScale;    // ブルームの画像に掛ける (段の数で割る)
        } settings;
        layout(set = 0, binding = 0) uniform sampler2D hdrImage;
        layout(set = 0, binding = 1) uniform sampler2D bloomImage; // 画面の半分の大きさ
        layout(location = 0) out vec4 outColor;

        vec3 Reinhard(vec3 c) { return c / (1.0 + c); }

        // Stephen Hill の ACES の近似 (https://github.com/TheRealMJP/BakingLab の ACES.hlsl)。
        // GLSL の mat3 は列ごとに並べるので、HLSL の表を転置して書く。
        vec3 Aces(vec3 c) {
            const mat3 inputMatrix = mat3(0.59719, 0.07600, 0.02840,
                                          0.35458, 0.90834, 0.13383,
                                          0.04823, 0.01566, 0.83777);
            const mat3 outputMatrix = mat3(1.60475, -0.10208, -0.00327,
                                           -0.53108, 1.10813, -0.07276,
                                           -0.07367, -0.00605, 1.07602);
            vec3 v = inputMatrix * c;
            vec3 a = v * (v + 0.0245786) - 0.000090537;
            vec3 b = v * (0.983729 * v + 0.4329510) + 0.238081;
            return clamp(outputMatrix * (a / b), 0.0, 1.0);
        }

        // Khronos PBR Neutral (https://github.com/KhronosGroup/ToneMapping)。
        vec3 Neutral(vec3 c) {
            const float startCompression = 0.8 - 0.04;
            const float desaturation = 0.15;
            float x = min(c.r, min(c.g, c.b));
            float offset = x < 0.08 ? x - 6.25 * x * x : 0.04;
            c -= offset;
            float peak = max(c.r, max(c.g, c.b));
            if (peak < startCompression) {
                return c;
            }
            const float d = 1.0 - startCompression;
            float newPeak = 1.0 - d * d / (peak + d - startCompression);
            c *= newPeak / peak;
            float g = 1.0 - 1.0 / (desaturation * (peak - newPeak) + 1.0);
            return mix(c, vec3(newPeak), g);
        }

        void main() {
            // 画面と HDR の画像は同じ大きさなので、同じ画素をそのまま読む。
            vec3 color = texelFetch(hdrImage, ivec2(gl_FragCoord.xy), 0).rgb;
            // ブルームは線形補間で画面の大きさに引き伸ばして読む。
            vec2 uv = gl_FragCoord.xy / vec2(textureSize(hdrImage, 0));
            vec3 bloom = texture(bloomImage, uv).rgb * settings.bloomScale;
            // 足すのではなく混ぜる。全体が同じ明るさなら、混ぜても明るさは変わらない。
            color = mix(color, bloom, settings.bloomStrength);
            color = max(color, vec3(0.0)) * exp2(settings.exposure);
            if (settings.curve == 1u) {
                color = Reinhard(color);
            } else if (settings.curve == 2u) {
                color = Aces(color);
            } else if (settings.curve == 3u) {
                color = Neutral(color);
            } else {
                color = clamp(color, 0.0, 1.0);
            }
            // リニアのまま書く。画面 (SRGB 形式) に書くときに GPU が sRGB にする。
            outColor = vec4(color, 1.0);
        }
        #endif
        ENDGLSL
    }
}
