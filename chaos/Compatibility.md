# Chaos Particles for URP 2.0.0-rc11 互換性検証

2026-12-18 / Windows x64 / AMD Radeon(TM) Graphics

購入者用 unitypackage を各版の新規プロジェクトに読み込み、Unity Editor で検証した。旧版の Windows Player ビルド、連続再生、他の GPU、他のパッチ版は今回の検証範囲外。

| Unity | URP | DX11 | DX12 | 6.7 基準画像との RGB 一致数 |
|---|---|---|---|---|
| 6000.7.0f1 | 17.7.0 | 合格 | 合格 | 基準 |
| 6000.3.27f1 | 17.3.0 | 合格 | 合格 | 72/72 |
| 6000.0.85f1 | 17.0.4 | 合格 | 合格 | 72/72 |
| 2022.3.62f1 | 14.0.12 | 合格 | 合格 | 72/72 |

## 判定内容

- 14 Prefab と4シーンを読み込み、欠落スクリプトを検査。シェーダー対応、Compute Shader の3カーネルの存在、Inspector 33項目、保存、複数選択、Undo/Redo、14方程式・36プリセットを確認。
- 各描画 API でプリセットごとに224×224のプレビューを1フレームずつ読み戻した。6.7 の同一 API・同一プリセットと比較し、旧版216枚すべての全画素で RGB が一致。アルファ、時間変化、シーン全体の見た目は比較対象外。
- 6.3 と6.0は同梱の3D Cross Platform設定、2022.3は同梱の3D設定に標準の Universal Renderer と URP アセットを作成して使用した。
- 6.3 と6.0は182ファイルが購入者用パッケージとバイト単位で一致。2022.3は175ファイルが一致し、残る7件は .cs.meta への標準 MonoImporter 設定の追記だけで、GUID は一致した。
- パッケージ SHA-256 は 77680015B05975E80D648E209E7FB6E731601F7DDB3B92F9C8E5A27E00EAAE26。

## 証跡と再実行

Verification/Results/Compat 配下の以下のフォルダに Import.log、DX11.log、DX12.log、Preview-*.png を保存。6.7の基準画像は Verification/Results/Normal/Project にある。

- 6000.3.27f1-20261218-081917
- 6000.0.85f1-20261218-084637
- 2022.3.62f1-20261218-083732

初回は長い配置パスで Unity 標準テストパッケージの .meta が欠落したため、短いパスに再導入した。再実行時は対応する版の Unity.exe と生成された検証プロジェクトのパスを指定する。

```powershell
./Verification/Release/Compatibility.ps1 -Version 6000.3.27f1 -BundledTemplate -EditorPath $editor
python Verification/Release/compat_package.py --allow-importer-defaults $project
./Verification/Release/ComparePreviews.ps1 -Project $project
```

## 新規インポート

6000.7.0f1 の初回は商品導入前に URP の BRDF.hlsl 処理中にメモリ不足で停止。別の新規プロジェクトで描画を無効にし、ワーカー数を2にして再試行した。終了コード0、読み込み後の182ファイルすべてが一致した。描画検査は上記の既存環境で実施した。

## 同梱テンプレートによる追加試験

6000.7.0f1 同梱の com.unity.template.urp-blank-17.3.2.tgz から設定を取得し、URP 17.7.0 と検証用の最小構成で新規作成。購入者用パッケージを読み込み、182ファイルの一致と、同一プロジェクトの DX11・DX12 の両方で COMPAT PASS を確認した。ログは Verification/Results/Compat/6000.7.0f1-20261217-225159 に保存。


