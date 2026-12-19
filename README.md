# Kituner ｜ 制作物

| 作品 | デモ・資料 |
| --- | --- |
| KINETIC DEBT | [紹介動画（55秒）](media/KINETIC_DEBT.mp4) · [ブラウザで遊ぶ](https://opengame.io/g/xxmqt7stib) |
| Bevy Patterns | [YouTube](https://youtu.be/AhknW4ErM0Q) |
| PulseBoard | [YouTube](https://youtu.be/eXOJAWsn-mM) |
| Vulkan 3D | [YouTube](https://youtu.be/hP2qf2B--tw) |
| Chaos Particles for URP | [公式サイト](https://kituner.github.io/kitunerer.github.io/chaos/) · [互換性テスト](chaos/Compatibility.md) |
| 動画・音声編集ツール | [実装例](editor/) |

## Vulkan 3D ｜ C++・GLSL

金属度と粗さで光の反射を表現。HDR描画にブルームとトーンマッピングを組み合わせました。

[反射モデル](vulkan/mesh.shader) · [ブルームの縮小処理](vulkan/bloom_downsample.shader) · [拡大合成](vulkan/bloom_upsample.shader) · [トーンマッピング](vulkan/tonemap.shader)

## Chaos Particles for URP ｜ Unity・HLSL

14種類のカオス軌道を使った36種類のエフェクト。UnityのInspectorで調整・保存できます。

[![Chaos Particles 公式サイト](media/particles.jpg)](https://kituner.github.io/kitunerer.github.io/chaos/)

## 動画・音声編集ツール ｜ Python・Tkinter

映像と音声をタイムライン上で編集できるデスクトップアプリです。

[モーションパス](editor/motion_path.py) · [アニメーション](editor/object_animation.py) · [ケプストラム解析](editor/cepstrum.py)

## KINETIC DEBT ｜ C++20・raylib・WebAssembly

速度を借りて谷を越え、着地で返すアクションゲーム。物理演算は120Hzで、全10コースのクリアをリプレイで自動検証します。

[![プレイ映像を見る](media/game.jpg)](media/KINETIC_DEBT.mp4)
