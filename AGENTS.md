# AGENTS.md

このドキュメントは、SagamiDLP リポジトリで開発を行う AI エージェント向けのガイドラインです。

---

## 1. プロジェクト概要と技術スタック

- **概要**: `yt-dlp` と `ffmpeg` を内部で呼び出し、動画・音声（MP3 / M4A / WAV）のダウンロード、音声品質・言語の選択、字幕言語の取得・SRT 保存、トリミング、プレイリスト/チャンネル選択ダウンロードを行う Windows 向けデスクトップアプリ（パッケージ名: `sagami-youtube-downloader`）。音声言語候補は `yt-dlp -F`、字幕候補は `yt-dlp --list-subs` の出力から取得する。
- **言語 / Edition**: Rust（Edition 2024、Rust 1.88 以降推奨）
- **UI フレームワーク**: `gpui` (`0.2.2`)
- **UI 言語**: 日本語（既定）、英語、中国語（簡体字）、韓国語。翻訳は `sagami-dlp-i18n` クレートで管理する。
- **主な依存クレート**:
  - `sagami-dlp-i18n`: UI 文言の多言語翻訳
  - `serde` + `toml`: 設定・ダウンロード履歴のシリアライズ (`%APPDATA%\SagamiDLP\config.toml`)
  - `serde_json`: GitHub Releases API 応答の解析
  - `sha2`: アプリ更新 MSI の SHA-256 検証
  - `thiserror`: 構造化エラー型 `AppError`
  - `dirs`: OS 標準ディレクトリの取得
  - `tracing` / `tracing-subscriber`: 構造化ログ出力
  - `windows-sys`: Win32 API（プロセス出力の ANSI デコードなど）
  - `embed-resource` (`build-dependencies`): Windows 実行ファイルへのアイコン埋め込み
- **外部ツール**:
  - `yt-dlp.exe` / `ffmpeg.exe`（`bin/` に配置して利用）
  - YouTube 抽出用の JavaScript ランタイム（環境内の Deno / Node.js / Bun / QuickJS を自動検出し `--js-runtimes` に渡す）
  - `curl.exe`: GitHub Releases の更新情報と MSI の取得（アプリ実行時の更新処理）

---

## 2. ディレクトリ構成と各フォルダの役割

```text
SagamiDLP/
├─ .github/workflows/
│  ├─ ci.yml               # push / pull_request 時の fmt, clippy, test チェック
│  └─ release.yml          # リリースビルド・配布ワークフロー
├─ assets/                 # アプリケーションアイコン (.ico)
├─ bin/                    # 開発・同梱用の yt-dlp.exe / ffmpeg.exe
├─ img/                    # README 用画像
├─ installer/
│  └─ main.wxs             # WiX Toolset v5 用 MSI 定義（インストール先・ショートカット選択）
├─ crates/
│  └─ sagami-dlp-i18n/
│     ├─ Cargo.toml        # 翻訳クレート定義
│     └─ src/
│        └─ lib.rs         # 対応言語、翻訳テーブル、翻訳テスト
├─ src/
│  ├─ main.rs              # エントリポイント (tracing 初期化、設定読込、gpui 起動)
│  ├─ lib.rs               # ライブラリクレートの公開モジュール定義
│  ├─ config.rs            # AppConfig / 出力形式・音質 / ファイル名テンプレート / 履歴管理
│  ├─ bin/
│  │  └─ update_helper.rs  # MSI の完了待ちと更新後のアプリ再起動を行う独立バイナリ
│  ├─ downloader.rs        # バイナリ・JS ランタイム検出、yt-dlp 引数生成、-F 音声言語解析、非同期実行・進捗解析
│  ├─ error.rs             # AppError 定義 (thiserror)
│  ├─ playlist.rs          # プレイリスト・チャンネル URL 判定と一覧取得 (--flat-playlist)
│  ├─ update/
│  │  ├─ mod.rs            # 更新モジュールの公開定義
│  │  ├─ yt_dlp.rs         # yt-dlp のアップデート処理・書き込み可能な更新先の準備
│  │  └─ app.rs            # GitHub Releases の確認・MSI 検証・更新ヘルパー起動
│  └─ ui/
│     ├─ mod.rs            # DownloaderApp の状態管理・イベント処理
│     ├─ input.rs          # 入力欄のフォーカス、Undo/Redo、貼り付け文字列の整形
│     ├─ playlist_dialog.rs # プレイリスト選択状態、検索結果の並べ替え・選択反転
│     ├─ screen.rs         # Render 実装・画面カード/モーダルのレイアウト
│     └─ components.rs     # 共通 UI コンポーネント（ボタン、ラベル、トグルスイッチ等）
├─ app.rc                  # Windows リソーススクリプト
├─ build.rs                # Windows アイコン埋め込み用ビルドスクリプト
├─ Cargo.toml              # 依存関係・パッケージ定義
└─ Cargo.lock
```

---

## 3. コーディング規約

### フォーマット・スタイル
- **フォーマッタ**: 標準の `rustfmt`（リポジトリ独自の `rustfmt.toml` はなし）に準拠する。
- **インデント・改行**: `cargo fmt` の出力を正とする。

### 命名規則
- **型・Struct・Enum**: `PascalCase`（例: `DownloaderApp`, `InputField`, `LastDownloadOutput`）
- **関数・メソッド・変数・モジュール**: `snake_case`（例: `start_download_process`, `parse_playlist_item`）
- **定数**: `SCREAMING_SNAKE_CASE`（例: `MAX_INPUT_HISTORY`, `QUALITY_OPTIONS`）

### 型定義・設計方針
- **エラーハンドリング**:
  - 失敗しうる処理は `Result<T, AppError>` を返し、ユーザー向けメッセージは自然な日本語で定義する（[src/error.rs](file:///D:/dev/SagamiDLP/src/error.rs)）。
  - UI スレッドでの回復不能でないエラーはパニックさせず、ステータスバーやエラーカードに表示する。
- **引数の数**:
  - `clippy::too_many_arguments`（上限 7 個）に抵触しないよう、関連するパラメータは `DownloadRequest` や `DownloadTarget` のような構造体にまとめる。
- **UI とロジックの分離**:
  - UI の翻訳は `crates/sagami-dlp-i18n/src/lib.rs` の `translate` を使う。日本語文言を翻訳キーとして登録し、画面に出す固定文言は `DownloaderApp::t` などを通して表示する。未登録キーはそのまま表示されるため、新しい文言を追加するときは英語・中国語（簡体字）・韓国語の訳も登録する。
  - `{count}` や `{version}` などの動的値は翻訳テンプレートを先に翻訳し、その後プレースホルダーを置換する。yt-dlp から取得したタイトル・言語名などの外部データは翻訳キーとして扱わない。
  - 表示用に翻訳する選択肢と、設定保存やダウンロード処理で使う内部値が異なる場合は、内部値を変更せず表示時に翻訳する。
  - 画面全体の状態とイベント処理は [src/ui/mod.rs](file:///D:/dev/SagamiDLP/src/ui/mod.rs)、入力欄のフォーカス・入力履歴は `src/ui/input.rs`、プレイリスト選択状態やソートは `src/ui/playlist_dialog.rs`、レイアウト描画は [src/ui/screen.rs](file:///D:/dev/SagamiDLP/src/ui/screen.rs)、汎用部品は [src/ui/components.rs](file:///D:/dev/SagamiDLP/src/ui/components.rs) に配置する。
  - クリップボードからの URL 自動検出は空の URL 欄に有効な YouTube URL がある場合のみ行う。
  - プレイリストの選択反転は検索結果に表示されている項目だけを対象とする。
  - 各テキスト入力欄はそれぞれ専用の `FocusHandle` を持ち、1 つの `FocusHandle` を複数要素で使い回さない。
- **非同期・スレッド処理**:
  - `yt-dlp` の実行や一覧取得などの重い I/O 処理は別スレッドで実行し、`std::sync::mpsc` チャネル経由で UI へイベントを通知する。
  - 音声言語候補は URL ごとに `yt-dlp -F` を別スレッドで実行して取得する。取得結果を UI に反映するときは、取得開始時の URL と現在の URL が一致することを確認し、古い URL の候補を表示しない。
  - 音声言語は yt-dlp が返す言語コードを設定に保存し、ダウンロード形式セレクターとファイル名テンプレートの `language` フィールドに使う。指定言語が利用できない場合のフォールバック動作を維持する。
  - 字幕候補は URL ごとに `yt-dlp --list-subs` を別スレッドで実行し、手動字幕・自動字幕を区別して表示する。字幕保存時は選択した言語コードを `--sub-langs` に渡し、両字幕種別を `.srt` として動画と同じフォルダに保存する。
  - MSI 更新は `src/bin/update_helper.rs` の独立プロセスに委譲する。ヘルパーは `%TEMP%` から実行し、親アプリの終了後に MSI を待機実行してからアプリを再起動する（インストール先のヘルパー自身をロックしないため）。
- **インストーラー**:
  - `installer/main.wxs` の標準 UI では、スタートメニューのショートカットを作成するかどうかを選択できる。初期値は作成する設定とする。
- **`unsafe` コード**:
  - 原則使用しない。Win32 API 呼び出し等でやむを得ず使用する場合は、`// SAFETY: ...` コメントで安全性の根拠を明記する。
- **テストの移植性**:
  - CI (`windows-latest` / 英語ロケール CP1252) とローカル開発環境（日本語環境 CP932 等）のどちらでも同じように成功するよう、ロケールや ANSI コードページ固有の文字に依存するアサーションを書かない。

---

## 4. ビルド・テスト・リンターの実行コマンド

CI（[.github/workflows/ci.yml](file:///D:/dev/SagamiDLP/.github/workflows/ci.yml)）で実行される標準コマンドは以下の通りです。

```powershell
# フォーマットチェック（整形する場合は cargo fmt）
cargo fmt --check

# リンター（全ターゲット、警告はすべてエラー扱い）
cargo clippy --all-targets -- -D warnings

# ユニットテストの実行
cargo test

# 翻訳クレートのユニットテスト（ルートの cargo test とは別に実行）
cargo test --manifest-path crates\sagami-dlp-i18n\Cargo.toml

# デバッグ / リリースビルド（更新ヘルパーもビルド）と実行
cargo build --release
cargo run --release

# 独立した MSI 更新ヘルパーのみビルド
cargo build --release --bin sagami-update-helper
```

> **Windows 環境での補足**:
> シェル上で `link.exe not found` が発生する場合は、Visual Studio 2022 (Build Tools) の `vcvars64.bat` を読み込んだ環境で上記コマンドを実行してください。

---

## 5. コード変更時の必須ルール

1. **変更後の検証を必須とする**:
   - Rust コードを変更した後は、必ず以下の順序でコマンドを実行し、エラーや警告がないことを確認すること。
     1. `cargo fmt --check`（差分があれば `cargo fmt` で整形）
     2. `cargo clippy --all-targets -- -D warnings`
     3. `cargo test`
2. **ユニットテストの追加**:
   - 翻訳を追加・変更した場合は、`cargo test --manifest-path crates\sagami-dlp-i18n\Cargo.toml` を実行し、対応する全言語の訳と、動的テンプレートのプレースホルダーが保持されることを確認すること。
   - 引数組み立て、出力パース、文字列整形、状態履歴、選択反転、チェックサム検証などを追加・変更した場合は、UI ウィンドウを起動せずに検証できる関数・構造体として切り出し、各モジュールの `#[cfg(test)] mod tests` にテストを追加すること。
   - `yt-dlp -F` の音声言語パース、言語別フォーマット選択、ファイル名テンプレートを変更した場合は、代表的な言語コード（例: `ak`）と候補がない場合のフォールバックをユニットテストで確認すること。
   - `yt-dlp --list-subs` のパースや字幕保存引数を変更した場合は、手動字幕・自動字幕の候補パース、選択言語、SRT 変換引数をユニットテストで確認すること。
3. **既存機能の回帰防止**:
   - CI と同じ条件（`-D warnings` や英語環境でのテスト実行）を常に意識して実装すること。
   - ユーザーに表示する文言（エラーメッセージ、ステータス表示、ボタンラベル等）は、既存の日本語表現とトーンを統一すること。
