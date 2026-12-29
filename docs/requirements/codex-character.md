# Codex のキャラ選択

## 目的

Codex の席が、アカウントで選んだキャラクターの本文を、Li+ の output style の読み込み役を通して一つだけ受け取るようにする。届けられないときは黙って別の本文や素の状態で起動せず、理由を出して止める。利用者の共通の指示は消さない。

## 要求

- **R-1 名前で選ぶ** — キャラクター欄には `.codex/output-styles/<名前>.md` の拡張子を除いた名前を書く。大文字小文字を区別し、ASCII の英数字で始まる英数字・`_`・`-` の 128 文字以下である。空欄は project の `.codex/config.toml` の `[liplus] output_style` に任せる。selector が無くても `.codex/output-styles` があれば `character_instance.md` を既定に使い、`false` は空欄の席の persona を無効にする。名前を書いた席は、既定の本文を選んだ本文で置き換え、一つだけ配る。共通の `developer_instructions` は変えない。
- **R-2 探す場所** — native の `config/read` が返す有効な project layer のうち、selector か style フォルダーを持つ最優先の root を使う。`disabledReason` のある layer は使わない。profile の `project_root_markers`・手動の `-c`・`--cd`・`CODEX_HOME` の探索条件を保つ。style の選択は project の設定だけで行い、profile・global・`-c` に置いた `[liplus]` は読まない。
- **R-3 読み込み役で解決する** — 読み込み役は Python 3.11 以上と、その root の Li+ の helper `.codex/hooks/codex-output-style.py` である。プレビューと起動・再開は同じ `resolve --cwd <有効 cwd> --root <信頼済み root> [--style <名前>]` を使い、本文は返させず、protocol_version 1・mode・name・root・sha256・byte_count・handler の metadata を検証する。本文を読むのは helper だけである。Windows で helper を走らせる Python は、PATH の先頭の `python.exe` のうち `Microsoft\WindowsApps` の下のものを飛ばして選び、外に無ければ `python` のままとする。Codex 自身が走らせる hook の行は Li+ の登録どおりであり、アプリは変えない。
- **R-4 専用 hook を確かめる** — 専用 handler は native の `hooks/list` で、project の source・enabled・trusted・同期実行・`additionalContextLimit=0`・startup／resume／clear／compact の一回ずつの登録を確かめる。登録が無い・変わって再信頼が要る・別 root の style handler と重なるときは起動を止める。本文の欠落・空・不正な UTF-8・frontmatter の不整合・境界外の symlink／junction・128 KiB 超は、読み込み役と同じ結果で拒み、旧い方式へは戻らない。エラーに本文・CLI の stderr・秘密を出さない。
- **R-5 名前だけを渡す** — アカウントの空でない選択名だけを `LI_PLUS_OUTPUT_STYLE` に置いて子へ渡す。本文は argv と環境に載せない。空欄の席では受け継いだ上書きを外し、project の既定を使う。元の config・style・共通の指示は書き換えない。プレビューは方式と選択名を出す。
- **R-6 読み込み役が無い席** — 読み込み役（project かホームの `.codex/output-styles` と専用の SessionStart hook）が見つからない席は、キャラクターを届けられない。本文ファイルの欠落・フォルダーの未信頼・hook の未信頼・読み込み役の不足は区別して表示する。キャラクター欄に名前があれば理由を出して起動を止め、空欄なら output style を使わない席として起動し、キャラクターを足さない。
- **R-7 共通の指示を読む** — その人の有効な developer instructions は、モデルを呼ばない native の `debug prompt-input` を、元の cwd・`--cd`・`--profile`・`-c`・`CODEX_HOME`・アカウントの環境で走らせて読む。ランダムな sentinel で `developer_instructions` を上書きした比較の実行と role／content の全体を照合し、その一か所の本文だけを取り出す。両方の同じ位置にある CLI 自身の `<tools>` ブロックは中身を比べない。指示の本文そのものが同じ形でも、そのまま取り出す。本文が無いときは他の permissions／skills／AGENTS を拾わない。比較が曖昧・TOML が壊れている・CLI が失敗・出力が 8 MiB 超・各実行が 15 秒超のときは起動を止め、CLI の stderr・他の指示・秘密はエラーに出さない。
- **R-8 失敗の記録** — output style の確認に失敗したときは app data の `logs/codex-style-probe.log` に、共通の指示の読み取りに失敗したときは `logs/codex-instructions-probe.log` に、既知の固定の工程コードだけを一行で足す（後者は UTC 時刻と所要ミリ秒も）。プレビューと起動のどちらの失敗でも足す。前者のコードは、探索・helper・hook それぞれの実行失敗・時間切れ・JSON の不正と、project・helper・hook・matcher・metadata・handler・本文の照合の失敗を区別する。後者は、一回目（`call1`）と二回目（`call2`）の `shell`・`execution`・`timeout`・`output_limit`・`exit`・`json` と、`options`・`prompt_shape`・`sentinel`・`comparison`・`unexpected_error` である。本文・子の出力・引数・環境変数・パスは書かない。書き込みの失敗は起動の判定を変えず、利用者向けのエラーも変えない。

## 適用範囲

- 種別 `Codex CLI` の席のキャラクター。app-server 方式の席が本文を `developerInstructions` で渡す形は [Codex の席を app-server 経由で起動する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-app-server.md)、読み込み役の設置と承認は [アカウントから読み込み役を用意する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-style-setup.md) が持つ。
- Claude Code の席のキャラクター（`--settings` の output style）はこのページの外である。同じ本文のファイルを Claude Code の席と共有できるが、共有のリンクと frontmatter はアプリが用意しない。
- 共通の指示と AGENTS・Li+ は保つが、キャラクターと競合する人格の指示に従うことは保証しない。

## 合格条件

- **R-1** — 名前 `persona` を書いた席には `persona.md` の本文だけが届き、既定の本文は届かない。
- **R-4** — 専用 hook を書き換えて信頼が外れた席は、helper を走らせる前に止まる。
- **R-5** — 長い本文の席でも起動の行の長さが変わらない。
- **R-6** — 読み込み役の無いフォルダーで、名前を書いた席は止まり、空欄の席はキャラクター無しで起動する。
- **R-7** — `<tools>` ブロックの中身だけが二回の実行で違っても本文が取り出せ、それ以外の違いでは止まる。
- **R-8** — 失敗の記録の行に、本文や子の出力が入らない。

## 確認方法

- **R-1**〜**R-5** — `sidecar/test/codex-style.test.mjs` の各テスト（「file-mode roots use only active native layers, nested priority and default directory」「default, false, account replacement and independent environments return metadata only」「file mode rejects missing, untrusted, modified, duplicate and partial handlers before helper execution」「loader failures and malformed protocol fail closed without exposing output」）。`sidecar/test/codex-runtime.test.mjs`「native layers and real installed Li+ v1 peer preserve common instructions and reject untrusted delivery」。
- **R-3** の Python の選び方 — `sidecar/test/codex-python.test.mjs` の各テスト。
- **R-6** — `sidecar/test/codex-style.test.mjs`「seat off suppresses only style keys without executing a broken loader; on never silently drops style」「selected characters distinguish missing body, untrusted folder, untrusted hook and missing loader」。
- **R-7** — `sidecar/test/codex-character.test.mjs` の各テスト、`sidecar/test/codex-character-native.test.mjs` の各テスト。
- **R-8** — `mcp-config` の `style_diagnostic` と `instructions_diagnostic` のテスト（`only_allowlisted_code_reaches_file`、`known_stage_and_elapsed_reach_the_line_and_nothing_else`、`unavailable_or_failed_writer_is_ignored` など）。`sidecar/test/codex-style.test.mjs`「process outcomes carry only a fixed stage code and preserve generic errors」。

## 実現

- [sidecar/src/codex-style.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/codex-style.mjs) — root の選択、helper の実行と metadata の検証、Python の選択
- [sidecar/src/codex-project.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/codex-project.mjs) — native の project layer の読み取り
- [sidecar/src/codex-character.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/codex-character.mjs) — 共通の指示の読み取り
- [crates/mcp-config/src/codex/style_diagnostic.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/style_diagnostic.rs)・[crates/mcp-config/src/codex/instructions_diagnostic.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/instructions_diagnostic.rs) — 失敗の記録
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — 起動とプレビューでの呼び出し
