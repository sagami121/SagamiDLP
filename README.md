<p align="center">
  <img src="img/header.png" width="60%"/>
  <br>
</p>

<p align="center">
  <a href="https://github.com/sagami121/SagamiDLP/releases/latest" style="text-decoration: none;">
    <img src="https://img.shields.io/github/release/sagami121/SagamiDLP.svg?style=for-the-badge&logo=github" alt="Release" />
  </a>
  <a href="https://github.com/sagami121/SagamiDLP/releases/latest" style="text-decoration: none;">
    <img src="https://img.shields.io/github/downloads/sagami121/SagamiDLP/latest/total.svg?style=for-the-badge&logo=github" alt="Downloads (Latest)" />
  </a>
  <a href="https://github.com/sagami121/SagamiDLP/releases" style="text-decoration: none;">
    <img src="https://img.shields.io/github/downloads/sagami121/SagamiDLP/total.svg?style=for-the-badge&logo=github" alt="Downloads (Total)" />
  </a>
  <img src="https://img.shields.io/badge/Rust-2024-orange.svg?style=for-the-badge&logo=rust" alt="Rust" />
</p>

# SagamiDLP

[yt-dlp](https://github.com/yt-dlp/yt-dlp) と [ffmpeg](https://ffmpeg.org/) を使って動画をシンプルにダウンロードする、Rust 製のデスクトップアプリです。UI には [gpui](https://www.gpui.rs/) を使用しており、起動が軽く、1 つの実行ファイルで動作します。

## 主な機能

- **マルチフォーマット対応**: MP4 / MKV (動画)、MP3 / M4A / WAV (音声のみ) を選択可能。
- **画質・フレームレート指定**: 解像度は Best〜360p、FPS は Any / 60 / 30 / 24 から選択。音声は MP3 / M4A のビットレートも指定でき、WAV は非圧縮で保存します。
- **音声言語の選択**: URL の音声形式を `yt-dlp -F` で調べ、検出された言語から選択。指定言語がない場合は利用可能な音声に切り替えます。
- **字幕の保存**: `yt-dlp --list-subs` で字幕言語を取得し、手動字幕・自動字幕を選んだ言語の SRT ファイルとして保存できます。
- **ファイル名テンプレート**: タイトル、投稿日、チャンネル、プレイリスト番号に加え、「タイトル - 言語」を選択できます。
- **時間指定ダウンロード (トリミング)**: 動画の特定の範囲 (開始〜終了) だけを保存。時間の形式 (`mm:ss` / `hh:mm:ss`) は入力中に検証され、誤りがあればその場で表示されます。
- **進捗表示とキャンセル**: タイトル、進捗率、ダウンロード速度、残り時間を表示。実行中はいつでも停止できます。
- **ダウンロード履歴**: 直近 15 件を一覧表示し、クリックで保存先のファイルをエクスプローラーで開けます。
- **設定の自動保存**: 保存先、形式、画質、トリミング設定は次回起動時に復元されます。
- **ダークテーマ UI**: 目に優しい配色のシンプルな画面。
- **キーボード操作**: `Enter` でダウンロード開始、`Tab` で入力欄の移動、`Esc` で編集解除。

## 使い方

1. **URL を入力**: 動画の URL を入力欄に貼り付けます (「貼り付け」ボタンも使えます)。
2. **保存先を選択**: 「参照」ボタンからフォルダを指定します。
3. **形式と品質を設定**:
   - **形式**: MP4 / MKV / MP3 / M4A / WAV から選択。
   - **解像度 / フレームレート**: 動画形式のときに選択できます (音声形式では無効になります)。
   - **音声品質 / 言語**: MP3 / M4A の音声品質を指定できます。音声言語は「候補を取得（-F）」を押して検出された候補から選びます。WAV は非圧縮のため音声品質設定の対象外です。
   - **字幕**: 詳細設定で字幕保存を有効にし、「候補を取得」で言語を選択します。手動・自動字幕を SRT 形式で保存します。
4. **トリミング (オプション)**: スイッチを ON にして、開始・終了時間を入力します。
5. **ダウンロード開始**: 「ダウンロードを開始」をクリックします。完了すると、結果カードからファイルの場所を開けます。

## システム要件

- **OS**: Windows 10/11 
- **外部ツール**: `yt-dlp` と `ffmpeg` が必要です (後述)。

## yt-dlp / ffmpeg の配置

アプリは次の場所を順に探し、最初に見つかった実行ファイルを使用します。

1. 実行ファイルと同じフォルダ
2. 実行ファイルと同じ場所の `bin/` フォルダ
3. 旧配置の `lib/` フォルダ
4. プロジェクト直下の `bin/` フォルダ (開発時)
5. 旧配置のプロジェクト直下 `lib/` フォルダ
6. 環境変数 `PATH` 上のフォルダ

配布版では、`yt-dlp.exe` と `ffmpeg.exe` を `bin/` に置いてください。見つからない場合は、画面右上に「yt-dlp / ffmpeg が見つかりません」と表示されます。

> YouTube 側の仕様変更により、`yt-dlp` が古いと動画を取得できなくなることがあります。ダウンロードに失敗する場合は、まず `yt-dlp` を最新版に更新してください。

## ビルド方法

### 事前準備

- [Rust](https://www.rust-lang.org/tools/install) 1.88 以降 (stable)
- Windows の場合: [Visual Studio Build Tools (MSVC)](https://visualstudio.microsoft.com/visual-cpp-build-tools/) の「C++ によるデスクトップ開発」
- `yt-dlp` と `ffmpeg` の実行ファイル

### ビルドと実行

```powershell
git clone https://github.com/sagami121/Sagami-Youtube-Downloader.git
cd Sagami-Youtube-Downloader

# bin/ に yt-dlp.exe と ffmpeg.exe を配置してから
cargo run --release
```

リリースビルドのみ行う場合:

```powershell
cargo build --release
```

生成物は `target/release/` に出力されます。配布するときは、実行ファイルと一緒に `bin/` フォルダ (`yt-dlp.exe` / `ffmpeg.exe`) を同梱してください。

### 開発用コマンド

```powershell
cargo fmt --check
cargo clippy -- -D warnings
cargo test
```

## プロジェクト構成

```
SagamiDLP/
├─ bin/                 # yt-dlp / ffmpeg の実行ファイル
├─ src/
│  ├─ main.rs           # エントリポイント (ウィンドウ起動のみ)
│  ├─ lib.rs            # ライブラリのルート
│  ├─ config.rs         # 設定・履歴の読み書き (TOML)
│  ├─ downloader.rs     # yt-dlp の起動・進捗解析・キャンセル
│  ├─ error.rs          # 独自エラー型 (thiserror)
│  └─ ui/               # gpui による画面
│     ├─ mod.rs         # 状態と操作ロジック
│     ├─ screen.rs      # レイアウト
│     └─ components.rs  # 共通部品 (ボタン・スイッチなど)
├─ Cargo.toml
└─ Cargo.lock
```

ダウンロード処理は別スレッドで実行され、進捗はチャネル経由で UI に渡されます。そのため、ダウンロード中も画面は固まりません。

## 設定ファイルとログ

- **設定ファイル**: `%APPDATA%\SagamiDLP\config.toml` 保存先、形式、画質、トリミング設定、履歴が保存されます。壊れた場合は、ファイルを削除すると初期設定に戻ります。
- **ログ**: `tracing` により標準出力へ出力されます。コンソールから起動すると確認できます。
- **ダウンロード失敗時**: 画面に yt-dlp の出力が表示されます。不具合を報告する場合は、その内容を添えてください (URL や保存先パスが含まれるため、共有前に確認してください)。

## 注意事項

このツールは、ダウンロードが許可されているコンテンツの個人利用を想定しています。配信元の利用規約や、お住まいの地域の著作権法を守ってご利用ください。

## ライセンス

このプロジェクトは [MIT License](LICENSE) の下で公開されています。
