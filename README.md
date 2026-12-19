# Kituner ｜ 制作物

| Chaos Particles for URP | Vulkan 3D |
| :---: | :---: |
| [<img src="media/chaos-cover.png" alt="Chaos Particlesの公式サイト" width="400">](https://kituner.github.io/kitunerer.github.io/chaos/) | [<img src="https://i.ytimg.com/vi/hP2qf2B--tw/maxresdefault.jpg" alt="Vulkan 3Dのデモ" width="400">](https://youtu.be/hP2qf2B--tw) |
| [公式サイト](https://kituner.github.io/kitunerer.github.io/chaos/) · [互換性テスト](chaos/Compatibility.md) | [YouTubeで見る](https://youtu.be/hP2qf2B--tw) · [ソースコード](https://github.com/Kituner/vulkan-3d) |
| **静的解析の研究 ｜ OCaml・Frama-C** | **MiniML インタプリタ ｜ Rust** |
| [<img src="media/ownership.svg" alt="Cのポインタ代入と所有権の移動" width="400">](research/) | [<img src="media/miniml.svg" alt="MiniMLでリストの合計を型推論・評価する例" width="400">](miniml/) |
| [研究紹介・解析例](research/) | [実装と使い方](miniml/) · [実行例](miniml/examples/sum.rs) |
| **KINETIC DEBT** | **Bevy Patterns** |
| [<img src="media/game.jpg" alt="KINETIC DEBTの紹介動画" width="400">](media/KINETIC_DEBT.mp4) | [<img src="https://i.ytimg.com/vi/AhknW4ErM0Q/maxresdefault.jpg" alt="Bevy Patternsのデモ" width="400">](https://youtu.be/AhknW4ErM0Q) |
| [紹介動画（55秒）](media/KINETIC_DEBT.mp4) · [ブラウザで遊ぶ](https://opengame.io/g/xxmqt7stib) | [YouTubeで見る](https://youtu.be/AhknW4ErM0Q) |
| **PulseBoard** | **動画・音声編集ツール** |
| [<img src="https://i.ytimg.com/vi/eXOJAWsn-mM/maxresdefault.jpg" alt="PulseBoardのデモ" width="400">](https://youtu.be/eXOJAWsn-mM) | [<img src="media/editor.jpg" alt="音声の分割と速度変更の画面" width="400">](editor/) |
| [YouTubeで見る](https://youtu.be/eXOJAWsn-mM) | [実装例を見る](editor/) |

## [静的解析の研究 ｜ OCaml・Frama-C](research/)

C言語のポインタが同じメモリを指すとき、どのポインタから読み書きできるかを、領域ごとの所有権を追跡して検証しています。

## [MiniML インタプリタ ｜ Rust](miniml/)

大学の演習に関連して、再帰関数やリストを扱うML系言語の処理系をRustで実装しました。単一化とlet多相による型推論に対応しています。

[実行例](miniml/examples/sum.rs) · [型推論](miniml/src/infer.rs) · [評価器](miniml/src/eval.rs) · [テスト](miniml/tests/demo.rs)

## Vulkan 3D ｜ C++・GLSL

金属度と粗さで光の反射を表現。HDR描画にブルームとトーンマッピングを組み合わせました。

[反射モデル](vulkan/mesh.shader) · [ブルームの縮小処理](vulkan/bloom_downsample.shader) · [拡大合成](vulkan/bloom_upsample.shader) · [トーンマッピング](vulkan/tonemap.shader)

## Chaos Particles for URP ｜ Unity・HLSL

14種類のカオス軌道を使った36種類のエフェクト。UnityのInspectorで調整・保存できます。

## 動画・音声編集ツール ｜ Python・Tkinter

映像と音声をタイムライン上で編集できるデスクトップアプリです。

[モーションパス](editor/motion_path.py) · [アニメーション](editor/object_animation.py) · [ケプストラム解析](editor/cepstrum.py)

## KINETIC DEBT ｜ C++20・raylib・WebAssembly

速度を借りて谷を越え、着地で返すアクションゲーム。物理演算は120Hzで、全10コースのクリアをリプレイで自動検証します。
