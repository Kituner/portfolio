# MiniML インタプリタ ｜ Rust

大学の言語処理系の演習に関連して作成した、ML系の式を扱うライブラリです。再帰関数、リスト、パターンマッチ、let多相に対応しています。

## 実行例

リストの先頭と残りをパターンマッチで取り出し、再帰的に合計します。

```ocaml
let rec sum = fun xs ->
  match xs with
    [] -> 0
  | x::rest -> x + sum rest
in sum [2; 3; 5];;
```

Rust 2024対応の環境で、このディレクトリから実行します。外部クレートは不要です。

```sh
cargo run --example sum
cargo test
```

[実行例](examples/sum.rs)では同じ式を型推論器と評価器に渡します。

```text
type = Int
value = 10
```

## 実装

- [字句解析](src/lexer.rs)と[構文解析](src/parser.rs)で入力を[抽象構文木](src/ast.rs)に変換します。
- [型推論](src/infer.rs)では単一化で型の制約を解き、letで束縛した関数を異なる型で再利用できるようにします。
- [評価器](src/eval.rs)は環境に保存した値を参照しながら式を評価します。

[テスト](tests/demo.rs)では、再帰による合計、異なる型での恒等関数の再利用、整数と真偽値の混在するリストの拒否を確認できます。
