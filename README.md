# c42checker-base

42 Tokyo (C / 42 Norm) 向け検証ツール群を統合実行する、Rust 製の LSP(Language Server Protocol) サーバーおよび共通基盤です。

`c42checker-vscode` および `c42checker-neovim` のバックエンドとして動作します。

## ビルド済みバイナリ (GitHub Releases)

push ごとに GitHub Actions (`.github/workflows/release.yml`) が `c42checker-lsp` をビルドして Releases に載せます (`main` 以外は pre-release)。

| 環境 | ファイル |
|---|---|
| Linux x86_64 (Ubuntu 22.04 でビルド) | `c42checker-lsp-x86_64-unknown-linux-gnu.tar.gz` |
| macOS arm64 | `c42checker-lsp-aarch64-apple-darwin.tar.gz` |
| Windows x86_64 | `c42checker-lsp-x86_64-pc-windows-msvc.zip` |

展開した `c42checker-lsp` を `PATH` の通った場所に置いてください。`SHA256SUMS` で検証できます。Windows 版はビルドと起動 (`--version`) まで確認する構成で、検証ツール (norminette / clang など) の実行は未検証です。空き容量の確認は Windows では行いません。

## ビルド・インストール

```bash
cargo build --release
cargo install --path .
```

ビルドすると `c42checker-lsp` バイナリが生成されます。

## テスト

```bash
cargo test
```

## macOS 対応

macOS (Apple Silicon / Intel) に対応しています。

```bash
xcode-select --install
brew install llvm gcc universal-ctags
pipx install norminette
```

* GUI エディタからの起動時にも `~/.local/bin`、`~/.cargo/bin`、`~/Library/Python/*/bin`、`/opt/homebrew/bin`、`/opt/homebrew/opt/llvm/bin`、`/usr/local/bin`、`/usr/local/opt/llvm/bin` と `SDKROOT` (`xcrun --show-sdk-path`) を自動で補完します。
* `/usr/bin/gcc` (Apple clang) や `/usr/bin/ctags` (BSD 版) をスキップし、Homebrew の GNU GCC や Universal Ctags を自動検出します。
* `valgrind` / ASan `detect_leaks=1` が非対応の環境向けに、macOS 標準の `leaks -atExit` を使うステップ `leaks` (`leaks (macOS)`) を備えています。

## 主な LSP コマンド (`workspace/executeCommand`)

* `c42checker.run` — 段階 0 (準備) → 段階 1 (静的検査) → 段階 2 (動的検査) の fail-fast 実行
* `c42checker.runStep` — 単一ステップ実行
* `c42checker.cancel` — 実行中断
* `c42checker.detectTools` — 外部ツール検出・ステップ/トグル定義の取得
* `c42checker.syncPrototypes` — Universal Ctags を用いたプロトタイプ自動同期
* `c42checker.regenerateCompdb` — `compile_commands.json` / `.clangd` の再生成
* `c42checker.cleanWorkDir` — `.c42checker/` の削除
* `c42checker.getContext` — デバッグ・ワークスペースコンテキスト取得

## 保存時の自動検査 (norminette / Norm の (*) 規則)

LSP の `textDocument/didSave` で `.c` / `.h` を受け取ると、**そのファイルだけ**を norminette と Norm の `(*)` 規則 (`normExtra`) で検査し、`textDocument/publishDiagnostics` で診断を更新します (`norm.onSave`、既定 `true`)。静的解析だけで、ファイルは書き換えません。

* 対象は通常の実行と同じです (`targetDir` 内で `normExclude` に一致しないもの)。`checks` で OFF の検査は実行せず、`c42checker.run` / `runStep` の実行中も何もしません (実行の結果が診断になります)。
* 連続して保存したときは、前の検査の結果を捨てます。実行 (`run` / `runStep`) の結果は、保存時の診断を置き換えます。
* 検査を終えると、通知 `$/c42checker/normSaved` (`{ file, count, ran, notes }`) を送ります。
* **診断の色はソースごとに分けます。** 設定 `norm.severity.norminette` (既定 `error`) / `norm.severity.normExtraError` (既定 `warning`) / `norm.severity.normExtraReview` (既定 `information`) に `error` / `warning` / `information` / `hint` を指定すると、LSP の DiagnosticSeverity (1〜4) になり、色はエディタのテーマが決めます (任意の色は使えません)。コンパイラなどの診断は重大度のままです。通常の実行の診断にも同じ色を使います。

## Python 対応 (flake8 / mypy / 型注釈の自動挿入)

`.py` を含むプロジェクトでは、段階 1 (静的) に次の項目が加わります。いずれも外部ツールを実行し、出力を診断 (Problems) にします。コードは実行しません。

| 項目 (`checks` の id) | 内容 | 既定 |
|---|---|---|
| `autotyping` | [autotyping](https://github.com/JelleZijlstra/autotyping) (LibCST ベース) で、`-> None` / 戻り値が literal の関数 / `__init__` などの魔法メソッドに型注釈を**静的に**挿入。未保存のファイルは触らず、変更前を `.c42checker/autotyping-backup/` に退避し、失敗時は元に戻す | OFF (ソースを書き換えるため) |
| `flake8` | `flake8` の結果を診断化 (プロジェクトの `setup.cfg` / `.flake8` / `tox.ini` を尊重) | ON |
| `mypy` | `mypy --strict` (`python.strict: false` で `--check-untyped-defs` のみ)。注釈の無い関数・引数・戻り値も error。`autotyping` で埋められなかった箇所はここで指摘される | ON |

実行順は `autotyping` → (既存の C 向け項目) → `flake8` → `mypy` で、**注釈を挿入してから検査**します。`.c` が無く `.py` だけのプロジェクトでは、C 向けの項目と `compile_commands.json` の生成は skip されます。

設定: `python.strict` (既定 `true`) / `python.exclude` (除外パターン、`normExclude` と同じ書式) / `python.autotypingProfile` (`safe` | `aggressive`) / `python.autotypingGuessNames` (引数名から型を推測する `--guess-common-names`、既定 `false`)。追加の引数は `compile.perStep.{autotyping,flake8,mypy}`。

外部ツールの入れ方: `pipx install flake8 mypy autotyping`。
