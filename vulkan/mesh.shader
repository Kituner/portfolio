// 3D メッシュ (立方体・球・床・モデル) を、金属・粗さの PBR (物理ベースのライティング) と影で描く。
// push constant は MeshTransform (vulkan/backend/pipeline/mesh_pipeline.hpp) と同じレイアウト。
// set 0 は光源・環境光・カメラ (SceneUniforms) とシャドウマップ (vulkan/backend/shadow/shadow_map.hpp)、
// set 1 は色に掛けるテクスチャ (使わない物体は白)。
//
// 光の当たり方は glTF や Unreal / Filament と同じ考え方 (Cook-Torrance):
//   拡散反射 = 非金属の色 / π                       (面の中に入って散らばる光)
//   鏡面反射 = D (GGX) * V (Smith) * F (Schlick)    (表面で跳ね返る光。ハイライト)
// 環境光は空と地面の2色を法線の向きで混ぜたもので近似する (映り込みの画像はまだない)。
Shader "Mesh/Lit" {
    Pass {
        // 前後関係は深度バッファで決まる。裏面は見えないので描かない。
        Cull Back
        Blend SrcAlpha OneMinusSrcAlpha, One OneMinusSrcAlpha

        GLSLPROGRAM
        layout(push_constant) uniform MeshTransform {
            mat4 viewProjection;
            vec4 rotation;
            vec3 translation;
            uint useNormalColor;
            vec3 baseColor; // リニア
            float metallic;
            vec3 emissive;  // リニア。1 を超えてよい
            float roughness;
        } transform;

        #ifdef VERTEX
        layout(location = 0) in vec3 inPosition;
        layout(location = 1) in vec3 inNormal;
        layout(location = 2) in vec2 inUV;

        layout(location = 0) out vec3 worldPosition;
        layout(location = 1) out vec3 worldNormal;
        layout(location = 2) out vec3 baseColor;
        layout(location = 3) out vec2 fragUV;

        vec3 rotateVector(vec4 q, vec3 v) {
            vec3 t = 2.0 * cross(q.xyz, v);
            return v + q.w * t + cross(q.xyz, t);
        }

        void main() {
            worldPosition = rotateVector(transform.rotation, inPosition) + transform.translation.xyz;
            gl_Position = transform.viewProjection * vec4(worldPosition, 1.0);
            worldNormal = rotateVector(transform.rotation, inNormal);
            // 法線の色は sRGB の色として作り、リニアにする (表示で元の色に戻る)。
            baseColor = transform.useNormalColor != 0u
                            ? pow(normalize(inNormal) * 0.5 + 0.5, vec3(2.2))
                            : transform.baseColor;
            fragUV = inUV;
        }
        #endif

        #ifdef FRAGMENT
        layout(location = 0) in vec3 worldPosition;
        layout(location = 1) in vec3 worldNormal;
        layout(location = 2) in vec3 baseColor;
        layout(location = 3) in vec2 fragUV;

        layout(set = 0, binding = 0) uniform Scene {
            mat4 lightViewProjection; // ワールド → シャドウマップ
            vec4 lightDirection;      // xyz: 物体から光源への向き
            vec4 lightColor;          // rgb: 光源の強さ
            vec4 skyColor;            // rgb: 真上からの環境光
            vec4 groundColor;         // rgb: 真下からの環境光
            vec4 eyePosition;         // xyz: カメラ
        } scene;
        layout(set = 0, binding = 1) uniform sampler2DShadow shadowMap;
        layout(set = 1, binding = 0) uniform sampler2D baseTexture;

        layout(location = 0) out vec4 outColor;

        const float PI = 3.14159265359;

        // 光が当たっている割合 (0: 影 〜 1: 日なた)。周りの 3x3 の平均で影の縁をぼかす。
        float Lit(vec3 position, vec3 normal) {
            // 法線の向きに少し浮かせて読むと、曲面に出る影のノイズが減る。
            vec4 clip = scene.lightViewProjection * vec4(position + normal * 0.02, 1.0);
            vec3 coord = clip.xyz / clip.w;
            if (coord.z >= 1.0) {
                return 1.0; // シャドウマップより奥 (光源の届く範囲の外)
            }
            vec2 uv = coord.xy * 0.5 + 0.5;
            vec2 texel = 1.0 / vec2(textureSize(shadowMap, 0));
            float sum = 0.0;
            for (int y = -1; y <= 1; ++y) {
                for (int x = -1; x <= 1; ++x) {
                    sum += texture(shadowMap, vec3(uv + vec2(x, y) * texel, coord.z));
                }
            }
            return sum / 9.0;
        }

        // D: 表面の細かい凹凸のうち、ハイライトの向き (H) を向いている割合 (GGX / Trowbridge-Reitz)。
        // a は粗さの 2 乗 (見た目の粗さが均等に変わるように)。
        float DistributionGgx(float NdotH, float a) {
            float a2 = a * a;
            float d = NdotH * NdotH * (a2 - 1.0) + 1.0;
            return a2 / (PI * d * d);
        }

        // V: 凹凸が自分の影になって光を遮る分 (高さ相関の Smith-GGX)。
        // 鏡面反射の式の分母 4 (N・L)(N・V) もこの中に入れてある。
        float VisibilitySmithGgx(float NdotV, float NdotL, float a) {
            float a2 = a * a;
            float lightTerm = NdotV * sqrt(NdotL * NdotL * (1.0 - a2) + a2);
            float viewTerm = NdotL * sqrt(NdotV * NdotV * (1.0 - a2) + a2);
            return 0.5 / max(lightTerm + viewTerm, 1e-5);
        }

        // F: 浅い角度から見るほど強く反射する (フレネル。Schlick の近似)。
        vec3 FresnelSchlick(vec3 f0, float cosTheta) {
            return f0 + (1.0 - f0) * pow(1.0 - cosTheta, 5.0);
        }

        // 環境光の鏡面反射を、映り込みの画像なしで近似する (Karis, "Physically Based Shading on Mobile")。
        vec3 EnvironmentBrdf(vec3 f0, float roughness, float NdotV) {
            const vec4 c0 = vec4(-1.0, -0.0275, -0.572, 0.022);
            const vec4 c1 = vec4(1.0, 0.0425, 1.04, -0.04);
            vec4 r = roughness * c0 + c1;
            float a004 = min(r.x * r.x, exp2(-9.28 * NdotV)) * r.x + r.y;
            vec2 ab = vec2(-1.04, 1.04) * a004 + r.zw;
            return f0 * ab.x + ab.y;
        }

        // 向き direction から来る環境光 (上は空、下は地面の色)。
        vec3 Hemisphere(vec3 direction) {
            return mix(scene.groundColor.rgb, scene.skyColor.rgb, direction.y * 0.5 + 0.5);
        }

        // 色はすべてリニアの値で計算する (HDR の画像に書き、トーンマッピングで画面の色にする)。
        void main() {
            vec3 N = normalize(worldNormal);
            vec3 V = normalize(scene.eyePosition.xyz - worldPosition);
            vec3 L = scene.lightDirection.xyz;
            vec3 H = normalize(L + V);
            float NdotV = max(dot(N, V), 1e-4);
            float NdotL = max(dot(N, L), 0.0);
            float NdotH = max(dot(N, H), 0.0);
            float VdotH = max(dot(V, H), 0.0);

            float metallic = transform.metallic;
            // 0 だとハイライトが 1 点に集まって見えなくなるので、少しだけ粗くする。
            float roughness = max(transform.roughness, 0.045);
            float a = roughness * roughness;
            vec3 albedo = baseColor * texture(baseTexture, fragUV).rgb;
            // 金属は色付きの光を鏡面反射し、拡散反射しない。
            // 非金属は鏡面反射が 4% ほど (色なし) で、残りは拡散反射。
            vec3 diffuseColor = albedo * (1.0 - metallic);
            vec3 f0 = mix(vec3(0.04), albedo, metallic);

            // 光源からの光
            vec3 direct = vec3(0.0);
            if (NdotL > 0.0) {
                vec3 F = FresnelSchlick(f0, VdotH);
                vec3 specular = DistributionGgx(NdotH, a) * VisibilitySmithGgx(NdotV, NdotL, a) * F;
                vec3 diffuse = diffuseColor / PI;
                direct = (diffuse + specular) * scene.lightColor.rgb * NdotL * Lit(worldPosition, N);
            }

            // 環境光。拡散反射は法線の向き、鏡面反射は反射した向きの空の色を使う。
            vec3 R = reflect(-V, N);
            vec3 ambient = diffuseColor * Hemisphere(N) +
                           EnvironmentBrdf(f0, roughness, NdotV) * Hemisphere(R);

            vec3 color = direct + ambient + transform.emissive;
            // つるつるの面のハイライトは非常に明るくなるので、HDR の画像 (16bit 浮動小数点。
            // 最大 65504) からあふれて無限大にならないよう抑える。
            outColor = vec4(min(color, vec3(60000.0)), 1.0);
        }
        #endif
        ENDGLSL
    }
}
