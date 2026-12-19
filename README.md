# Kituner ｜ グラフィックス・ゲーム・映像編集

GPUで光や粒子を描く処理から、映像の動きを時間軸で編集するツールまで、実装例と動作映像をまとめました。

## デモ映像

| 作品 | 視聴 |
| --- | --- |
| 01 KINETIC DEBT | [ゲーム紹介・55秒](media/KINETIC_DEBT.mp4) · [ブラウザで遊ぶ](https://opengame.io/g/xxmqt7stib) |
| 02 Bevy Patterns | [YouTubeで見る](https://youtu.be/AhknW4ErM0Q) |
| 03 PulseBoard | [YouTubeで見る](https://youtu.be/eXOJAWsn-mM) |
| 04 Vulkan 3D | [YouTubeで見る](https://youtu.be/hP2qf2B--tw) |

## Vulkan 3D ｜ C++・Vulkan・GLSL

金属と非金属で光の反射がどう変わるかを、材質のパラメータで表現します。[メッシュシェーダーのコード](vulkan/mesh.shader)では、粗さに応じてハイライトの広がりを変えるGGX分布と、見る角度に応じて反射率を変えるSchlick近似を組み合わせています。

明るい部分の光を周囲に広げるため、画像を[段階的に縮小](vulkan/bloom_downsample.shader)してから[拡大して合成](vulkan/bloom_upsample.shader)します。[トーンマッピング](vulkan/tonemap.shader)では、HDRの輝度を画面に表示できる範囲に変換します。

## Chaos Particles for URP ｜ Unity・HLSL

![Chaos Particles の紹介映像から](media/particles.jpg)

36種類のパーティクルをUnityのInspectorから選択し、調整した結果を別のプリセットとして保存できます。制作環境が変わっても同じ見た目になるかを調べるため、Unity Editor 4バージョンでDX11とDX12を比較しました。基準版以外の3バージョンでは、それぞれ72枚すべてのRGB値が基準画像と一致しました。

[検証環境・バージョン別の結果](chaos/Compatibility.md)

## 動画・音声編集ツール ｜ Python・Tkinter

タイムライン上で映像や音声の素材を編集するデスクトップアプリです。図形の動きを指定する[モーションパス](editor/motion_path.py)と[アニメーション処理](editor/object_animation.py)、音声を解析する[ケプストラム処理](editor/cepstrum.py)を抜粋しています。

## KINETIC DEBT ｜ C++20・raylib・WebAssembly

[![プレイ映像を開く](media/game.jpg)](media/KINETIC_DEBT.mp4)

速度を借りて谷を越え、着地の勢いで返済するアクションゲームです。物理演算を毎秒120回の固定周期で進め、描画とゲームルールを分離しました。記録した操作を再生して全10コースをクリアできるか自動検証します。

---

選考用の実装抜粋です。各プロジェクトのビルド一式、販売用パッケージ、編集に使った市販楽曲は含めていません。
