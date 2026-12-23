# infst

beatmania IIDX INFINITAS のスコアトラッカー。

Rust Edition 2024 を使用。

## プロジェクト構成

```
crates/
├── infst/        # コアライブラリ（ゲームロジック、メモリ読み取り）
└── infst-cli/    # CLI アプリケーション
```

## 開発コマンド

```bash
cargo build          # ビルド
cargo test           # テスト実行
cargo run            # CLI 実行（Windows のみ動作）
```

## CI/CD

GitHub Actions でビルド・リリースを自動化。

- **ci.yml**: PR/push 時に test, clippy, build-windows を実行
- **release.yml**: タグ push (`v*`) で Windows バイナリをビルドしリリース作成

## デバッグコマンド

INFINITAS のバージョン変更時にメモリ構造を調査するためのコマンド群。

### オフセット検索・状態確認

```bash
# オフセット検索（対話的）
infst find-offsets

# ゲーム・オフセット状態表示
infst status

# メモリ構造情報をダンプ
infst dump
```

### メモリ分析

```bash
# メモリ構造の分析（デバッグモード）
infst analyze

# 特定アドレスのメモリ構造探索
infst explore --address 0x1431B08A0

# メモリの生バイトダンプ
infst hexdump --address 0x1431B08A0 --size 256 --ascii
```

### 検索・スキャン

```bash
# メモリ検索
infst search --string "fun"              # 文字列検索（Shift-JIS）
infst search --i32 9003                  # 32bit整数検索
infst search --pattern "00 04 07 0A"     # バイトパターン検索（?? でワイルドカード）

# カスタムエントリサイズでスキャン
infst scan --entry-size 1200
```

### エントリ構造調査

```bash
# 楽曲エントリの自動解析（song_id 指定、stride 自動検出、フィールド annotated dump）
infst probe-entry --song-id 1001
```

### ユーティリティ

```bash
# アドレス間のオフセット計算
infst offset --from 0x1431B08A0 --to 0x1431B0BD0

# 楽曲エントリ構造の検証
infst validate song-entry --address 0x1431B08A0
```

## データエクスポート

全曲のプレイデータ（スコア、ランプ、ミスカウント、DJ ポイント等）をエクスポートする。

```bash
# TSV形式でファイルに出力（デフォルト）
infst export -o scores.tsv

# JSON形式でファイルに出力
infst export -o scores.json -f json

# 標準出力にTSV出力
infst export

# 標準出力にJSON出力
infst export -f json
```

### オプション

| オプション          | 説明                                   |
| ------------------- | -------------------------------------- |
| `-o, --output`      | 出力ファイルパス（省略時は標準出力）   |
| `-f, --format`      | 出力形式: `tsv`（デフォルト）/ `json`  |
| `--pid`             | プロセスID（省略時は自動検出）         |

## データ同期

メモリから直接読み取ったプレイデータを Web サービスに一括アップロードする。

```bash
# ログイン済みの場合（credentials を使用）
infst sync

# エンドポイントとトークンを明示指定
infst sync --endpoint https://infst.dqn270.workers.dev --token <TOKEN>

# 環境変数で指定
INFST_API_ENDPOINT=https://infst.dqn270.workers.dev INFST_API_TOKEN=<TOKEN> infst sync
```

### オプション

| オプション     | 説明                                           |
| -------------- | ---------------------------------------------- |
| `--endpoint`   | API エンドポイント URL（環境変数対応）         |
| `--token`      | API トークン（環境変数対応）                   |
| `--pid`        | プロセスID（省略時は自動検出）                 |

### 動作

1. ゲームプロセスのメモリからスコアデータを読み取り
2. 全曲 × 全難易度（SP+DP）のランプ・EXスコア・ミスカウントを収集
3. `NO PLAY`、譜面なし（total_notes == 0）、**レベル11/12以外**をフィルタ
4. `/api/lamps/bulk` に一括 POST

**注意**: 現在はレベル11/12の譜面のみ同期対象。

API はべき等のため、何度実行しても安全。

## アーキテクチャ

### infst モジュール構成

| モジュール         | 役割                                               |
| ------------------ | -------------------------------------------------- |
| `chart/`           | 楽曲・譜面データ構造                               |
| `play/`            | ゲームプレイデータ（PlayData, Judge, Settings 等） |
| `process/`         | Windows プロセスメモリ読み取り                     |
| `score/`           | スコアデータ管理                                   |
| `session/`         | セッション管理、TSV/JSON 形式                      |
| `export/`          | データエクスポート（ExportFormat trait）           |
| `offset/`          | メモリオフセット検索・管理                         |
| `offset/searcher/` | オフセット検索のサブモジュール群                   |
| `debug/`           | メモリダンプ、スキャン、ステータス表示（要 feature） |
| `infst/`           | メインアプリケーションロジック                     |
| `prelude.rs`       | よく使う型の再エクスポート                         |
| `error.rs`         | エラー型定義                                       |

### export サブモジュール

| サブモジュール    | 役割                                     |
| ----------------- | ---------------------------------------- |
| `format.rs`       | ExportFormat trait 定義                  |
| `tsv.rs`          | TSV エクスポーター実装                   |
| `json.rs`         | JSON エクスポーター実装                  |
| `console.rs`      | コンソール出力（色付き表示）             |
| `comparison.rs`   | 自己ベスト比較ロジック                   |
| `tracker.rs`      | トラッカーデータエクスポート（TSV/JSON） |

### offset/searcher サブモジュール

| サブモジュール       | 役割                                       |
| -------------------- | ------------------------------------------ |
| `core.rs`            | OffsetSearcher 構造体と基本操作            |
| `song_list.rs`       | SongList 検索ロジック                      |
| `gameplay.rs`        | 実行コード参照によるプレイデータ位置検出           |
| `data_map.rs`        | DataMap/UnlockData 検索・検証              |
| `buffer.rs`          | バッファ管理とパターン検索ヘルパー         |
| `interactive.rs`     | 対話的オフセット検索ワークフロー           |
| `validation/`        | オフセット候補のバリデーション関数         |
| `pattern.rs`         | パターン検索ユーティリティ（memchr 使用）  |
| `constants.rs`       | 検索関連の定数                             |
| `types.rs`           | 検索結果の型定義                           |
| `utils.rs`           | ユーティリティ関数                         |
| `legacy.rs`          | レガシーシグネチャ検索（feature-gated）    |

### 主要な型

- `PlayData` - プレイ結果データ
- `Judge` - 判定データ（PGreat, Great 等）
- `SongInfo` - 楽曲メタデータ
- `Chart`, `ChartInfo` - 楽曲+難易度情報
- `UnlockData` - アンロック状態
- `Settings`, `RawSettings` - プレイ設定（生データ構造含む）
- `GameStateDetector` - ゲーム状態検出
- `ScoreMap`, `ScoreData` - ゲーム内スコアデータ
- `EntryLayout` - 同期・エクスポート・追跡で共有する検証済みレイアウトと文字コード
- `OffsetsCollection` - メモリオフセット集
- `OffsetSearcher`, `OffsetSearcherBuilder` - オフセット検索（Builder パターン対応）
- `SessionManager` - セッション管理
- `Infst`, `InfstConfig`, `GameData` - メインアプリケーション（設定外部化対応）
- `ExportFormat`, `TsvExporter`, `JsonExporter` - エクスポート形式（trait ベース）
- `PersonalBestComparison` - 自己ベスト比較結果

### Feature Flags

| Feature             | 説明                                               |
| ------------------- | -------------------------------------------------- |
| `debug-tools`       | debug モジュールを有効化（CLI 用、本番向けでない） |
| `legacy-signatures` | レガシーシグネチャ検索コードを有効化               |

## 参照資料

本家 C# 実装は `.agent/Reflux/` にあり。機能追加・バグ修正時に参照。

## リリース手順

1. Cargo.toml のバージョンを更新（infst, infst-cli 両方）
2. `git tag vX.Y.Z` でタグをつける
3. `git push --tags` で push

## 注意事項

- Windows 専用（INFINITAS のメモリを読み取るため）
- 追跡起動時はコンソールの Quick Edit を無効化する。文字選択で I/O が停止し、リザルトを取り逃すため
- macOS/Linux ではビルドは通るがメモリ読み取り機能は動作しない
- Shift-JIS エンコーディング処理あり（日本語タイトル対応）
- プレイデータ位置は実行コードのシグネチャから検出（後述）
- `offsets.txt` は未使用
- **このファイルは実装と同期して最新の状態を保つこと**

## オフセット検索の仕組み

### 検索戦略

楽曲テーブルはデータパターン、プレイデータは実行コード参照から検出する：

1. **SongList**: 2段階フォールバック
   - 第1段階: `"5.1.1."` パターン検索 + 同期用テーブルのレイアウト・曲数検証。未検出時は従来の song count バリデーション
   - 第2段階（フォールバック）: `[song_id=1001, folder=43]` パターン検索
   - 検出後: **entry stride 自動検出**（次の有効エントリまでの距離を動的計算）
2. **JudgeData / PlaySettings / PlayData**: PE の実行可能セクション内でシグネチャを検索し、RIP 相対参照から位置を解決する。構造体ごとに複数の目印を持ち、1 つでも一致すればよいが、一致したものが別々の位置を指したらエラーにする
3. **CurrentSong**: 位置を固定しない。`find_current_chart` が JudgeData 以降 0x800 バイトから、曲 ID・難易度・ノーツ数が曲データベースと一致する場所を毎回探す（後述）
4. **DataMap/UnlockData**: パターン検索

スコアデータ（1・4）とプレイ状態（2・3）は別々に検出する。プレイ状態だけが見つからない場合、追跡は `run_scores_only` に切り替わり、ゲームが保存した自己ベストの変化を `tracker.tsv` に記録し続ける。

キャッシュ再利用時もプレイデータの参照先を再検出し、3 つの位置すべてを照合する。更新対応時は [メモリレイアウト対応手順](docs/memory-layouts.md) に従い、ゲームのリザルトと実値を照合する。

### Entry Stride 自動検出

`OffsetsCollection.song_entry_size` に検出結果を保存。`detect_entry_stride()` のアルゴリズム:

1. SongList 先頭から 16KB 読み取り
2. 先頭エントリの `[song_id, folder]` を検証
3. 0x200 以降、16バイト境界で次の有効な `[song_id(1000-50000), folder(1-200)]` ペアを走査
4. 候補 stride で 3 件以上のエントリが存在すれば確定
5. 検出した stride と複数曲の内容を既知プロファイルで検証する。未対応形式ではエラーにする

これにより、エントリサイズが変わっても SongList の検出とイテレーションは自動的に動作する。

### Entry Field Layout 自動検出

`EntryLayout::detect()` がエントリ内のフィールド位置を自動検出する。`OffsetsCollection.entry_layout` に保存。

検出アルゴリズム（複数エントリのクロスバリデーション）:

1. **song_id + folder**: `[i32(1000-50000), i32(1-200)]` ペアを4バイト境界で走査。全エントリで一致するオフセットを採用
2. **テキストブロック**: 64バイト単位で有効な Shift-JIS 文字列を走査。最初の非空ブロックが title
3. **levels**: テキスト領域後方で、10連続バイトが全て [0,12] のパターンを走査
4. **BPM/notes, EX scores, lamps**: levels 以降の u32 配列を走査（オプション）

検出済みバージョン:

| Version | song_id | title | levels | 検出結果 |
|---------|---------|-------|--------|---------|
| 1 (0x3F0) | 0x270 | 0x000 | 0x120 | OK |
| 2 (0x4B0) | 0x330 | 0x000 | 0x1E0 | OK |
| 3 (0x630) | 0x000 | 0x180 | 0x360 | OK |

検出失敗時は `EntryLayout::v3_default()` にフォールバック（従来のハードコード値と同等）。

### プレイデータ検出の注意

2026111100 では相対探索が JudgeData を 16 バイト後方に誤検出し、CurrentSong のノーツ数を曲 ID として採用した。判定数・設定値が範囲内というだけでは位置の証拠にならない。`gameplay_offsets_tests.rs` はこの誤検出、未プレイ状態、シグネチャ欠落・曖昧性を検証する。

`CodeSignature.disp_offset` は命令先頭からのオフセット。PlaySettings のシグネチャは P1 の分岐まで含め、P2 の類似コードと区別する。旧相対探索へのフォールバックは行わない。

### SongEntry 構造体のバージョン履歴

| Version | Entry Size | song_id Offset | title Offset | Layout |
|---------|-----------|----------------|-------------|--------|
| 1 (2025122400) | 0x3F0 (1008) | 0x270 | 0x000 | title-first |
| 2 (2026012800) | 0x4B0 (1200) | 0x330 | 0x000 | title-first (3 fields added) |
| 3 (2016051600) | 0x630 (1584) | 0x628 | 0x178 | metadata-first, song_id last, score embedded |

Version 3 以降のフィールド位置は `EntryLayout::supported()` が定義する。レコードは song_id と folder で**終わる**。その直後は次の曲のデータなので、ID を後ろのタイトルと組み合わせると、スコアが 1 曲ずつずれる。

0x370 は BPM であり、total_notes ではない（全難易度が同一値）。

### 新バージョン対応時

1. `cargo run --features debug-tools -- probe-entry --song-id 1001` でエントリ構造を自動解析
   - entry stride の変化を自動検出
   - フィールドの位置ずれを annotated dump で確認
2. `cargo run --features debug-tools -- status` でオフセット検出状態を確認
3. 検出されたオフセットと `.agent/offsets-*.txt` の期待値を比較
4. フィールドオフセットが変わった場合は `chart/song.rs` の定数を更新
5. プレイデータ位置が変わった場合は実行コードの参照先と実値を照合し、必要なら `signature.rs` のシグネチャを更新
6. 回帰テストと実機のリザルト照合を行い、キャッシュ再利用時にも正しい位置になることを確認

### 過去の教訓

- **検索範囲は狭い方が安全**: 広い検索範囲は誤検出の原因になる
- **Cross-validation が重要**: 単体のバリデーションは弱いため、関連オフセット同士の整合性をチェック
- **all zeros の許容は危険**: 間違ったアドレスでも zeros が入っている可能性があるため、オフセット検索時は拒否する
- **定数値はバージョンごとに検証**: 新バージョン対応時は必ず実際の値と比較して更新
- **エントリサイズはハードコードしない**: `detect_entry_stride()` で自動検出し、`OffsetsCollection.song_entry_size` に保存する。イテレーション stride はこの値を使う
- **構造体レイアウトは大幅に変わり得る**: Version 3 でフィールドの並びが変わり、score data がエントリ内に統合された。`"5.1.1."` パターンも SongList から離れた位置に移動し、フォールバック検索(`[song_id=1001, folder]` パターン)が必須になった
- **`probe-entry` を最初に使う**: 新バージョン調査時は `infst probe-entry --song-id 1001` で構造を把握してから修正に着手する
- **フィールド解釈はゲーム動作で検証する**: メモリ構造調査で「このオフセットは X だ」と判断したら、ゲームの実際の表示（DJ LEVEL、ノーツ数等）と照合する。全難易度で同一値のフィールドは note count ではなく BPM の可能性が高い
- **ScoreMap 変更後はパフォーマンス確認**: リンクリスト走査ロジック変更後は初期化時間を計測する。`visited` セット共有、走査範囲拡大がボトルネックになり得る
- **ID とタイトルの対応は実スコアで検証する**: ID を 1 件前のタイトルと組み合わせていたため、`export` と追跡のスコアが 1 曲ずつずれていた。`verify_score_alignment` は理論値を超えるスコアや存在しない譜面のスコアを数え、多ければ書き出しを拒否する
- **Web の charts-lamps 結合は title + difficulty で行う**
- **Shift-JIS デコード後は必ず trim**: テキストテーブルのタイトルに末尾スペースが含まれることがあり、title ベース JOIN が失敗する
- **INFINITAS 未収録曲のフィルタリング**: エントリテーブルにはアーケード専用曲も含まれる。`iidxapi/infinitas/music.json` で INFINITAS 収録曲リストを取得し、normalize 時にフィルタする
- **Reflux (C# 参照実装) を先に確認する**: メモリ構造の調査で行き詰まったら、`.agent/Reflux/` の実装を確認する。旧バージョンのレイアウト情報が新バージョンの手がかりになる

### CurrentSong 構造体

プレイ中または直前にプレイした譜面。プレイ開始の直前に書き換わり、次の開始まで残る。JudgeData からの距離は更新で変わる（2026111100 までは 0x1E4、2026121600 は 0x224）ため、`find_current_chart` が中身で探す。見つからない場合は、PlayData の EX SCORE が判定数と一致することだけで記録する。

| Offset | Size | Field |
|--------|------|-------|
| 0x00 | 4 | song_id (i32) |
| 0x04 | 4 | difficulty (i32) |
| 0x08 | 4 | unknown (i32) |
| 0x10 | 4 | total_notes (u32) - grade 計算に使用 |
| 0x1C | varies | identifier (ASCII) |

### V3 ゲーム状態検出

V3 では `STATE_MARKER_1` (judge_data + 0xD8) がプレイ中に 1 にならないことがある。SongSelect のスティック・ロジックは `song_select_marker == 1` の間のみ有効にし、0 になったら ResultScreen への遷移を許可する。SongSelect → ResultScreen の直接遷移やリザルト画面での起動時は安定した結果をポーリングする。CurrentSong の曲 ID・難易度と PlayData の EX SCORE が判定数と一致してから記録する。ゲーム側の曲 ID は `GAME_SONG_ID_RANGE`（1000〜90000）で検証し、80000 番台の INFINITAS 専用曲も扱う。

### Web Sync アーキテクチャ

charts テーブルと lamps テーブルの結合は **title + difficulty** ベース（song_id は使わない）。

| データ | ソース | title フィールド |
|--------|--------|-----------------|
| charts.infinitas_title | export → tracker.tsv → normalize → title-mapping.json | V3 エントリテーブルの Shift-JIS タイトル (encoding_fixes 適用済み) |
| lamps.title | sync → `chart/text_table.rs` | レイアウトに応じた Shift-JIS / UTF-16 デコード (fix_title_encoding + trim 適用) |

同期・エクスポート・追跡の楽曲メタデータは `EntryLayout::supported()` を共有する。未知の形式を V3 として読むフォールバックは使わない。同期では全レコードの文字コード・ID・難易度を検証してから送信する。ゲーム更新への対応時は [メモリレイアウト対応手順](docs/memory-layouts.md) を読み、失敗する回帰テストを追加してから共有定義を修正する。プレイ状態や ScoreMap の構造は別途検証する。

normalize は難易度表にない INFINITAS 収録の SP☆11/12 譜面を、normal/hard それぞれの表へ「未定」として追加する。掲載済み譜面の評価・属性は保持し、タイトルと難易度で重複を防ぐ。

`just update-charts` で export → normalize → charts sync → lamps sync の全パイプラインを実行。

### TSV フォーマット

tracker.tsv は Column 0 = Song ID, Column 1 = Title。追跡は既存の tracker.tsv を読み戻さない。
