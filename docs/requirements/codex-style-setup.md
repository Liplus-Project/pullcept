# アカウントから読み込み役を用意する

## 目的

Codex のキャラクターの読み込み役（Li+ の loader と専用の SessionStart hook）を、アカウントの保存の操作から用意し、承認まで済ませられるようにする。承認は同梱の物とその置き場所だけに与え、利用者の他の設定・hook・本文は変えない。

## 要求

- **R-1 選択** — Codex のキャラクター欄の「Codex output-style」は「既存の動作を維持」「オン」「オフ」を選ぶ。未指定の既存アカウントは従来の選択を保つ。「既存の動作を維持」と「オフ」での保存は承認を足さない。保存で走っている席を再起動しない。
- **R-2 オンで保存すると設置する** — 明示的にオンで保存すると同梱の loader を設置し、native の `config/read`・`config/batchWrite`・`hooks/list` で対象のフォルダーと同梱の専用 hook を承認する。保存の前にその範囲を短く示す。資材は Li+ loader の固定の snapshot として実行ファイルに埋め込み、ネットから取らない。Python 3.11 以上は別に要る。
- **R-3 承認の範囲** — 承認は本文や任意の hook には与えない。同梱版と一致する helper の bytes（LF／CRLF の両方）を保存し、その digest・canonical の command・root・設定の場所・native の currentHash を承認の直前に確かめ直す。native が返す鍵の `trusted_hash` だけを書き換え、他の `hooks.state` を保つ。ホームの共通の index に別の hash の承認があれば上書きせずに失敗する。アカウントの環境を開いた同じ `CODEX_HOME` を使い、profile の探索の設定を保つ。
- **R-4 フォルダーの信頼** — フォルダーの信頼は、既存の `projects` の同じパスの表を探して `trust_level` だけを書き換える。Windows の大文字小文字だけの差は既存の表記を保つ。Codex が認識しない区切り文字の表記の表は、その表の全フィールドを保ったまま、native API の一つの version 付きの batch で正しい鍵への追加と旧い鍵の削除を行う。重複した表を残さない。鍵を移す表の中のコメントと書式だけは、native API の書き直しで変わり得る。同じパスの表に違う値が競合するとき・version が変わったときは中止し、成功と出さない。config 全体を手で書き直さない。
- **R-5 ホームの cwd** — 作業ディレクトリの `.codex` が実際の `CODEX_HOME` のときは、user 全体の `hooks.json` に専用 hook を足さず、その process の `-c hooks.SessionStart=[...]` に同じ command を載せる。cwd は変えない。source（`sessionFlags`）・設定の場所・index・command を確かめる。既存の inline の SessionStart や同じ鍵の CLI の上書きと競合するときは既存を保って失敗する。以前の版がホームに作った登録は、同梱の helper と専用の登録が一致するときだけオンの保存で取り除き、他の登録と本文を残す。選択の無い「既存の動作を維持」や「オフ」の席には process の hook を足さない。
- **R-6 席ごとの選択** — 選択は席ごと、設置したファイルと本文はフォルダーで共有する。オフの席は、名前があっても専用の style hook の鍵を起動の `hooks.state` で無効にする。共有のスクリプト・本文・selector・関係の無い hook は消さず、利用者の developer instructions を保つ。オンで名前が空なら project の既定を使い、既定が無効なら名前と本文を求めて起動を止める。名前や本文があるのに届けられないときも起動を止める。
- **R-7 既定を壊さない** — 既存の config の selector（`false` を含む）と style フォルダーの暗黙の既定を保つ。selector も style フォルダーも無かったときだけ、本文の保存に先立って `[liplus] output_style=false` を足し、未選択の他の席が `character_instance.md` を求めないようにする。その席の空でないキャラクター名はこの共有の `false` より優先する。既存の TOML と hooks・同梱版と互換な Li+ の登録は保ち、再保存で増やさない。
- **R-8 失敗の扱い** — 異なる helper・不正な TOML／JSON・競合する専用の登録・通常のファイルでない置き場は、具体的なパスと理由を出して上書きしない。設置は先に検証し、途中の書き込みの失敗では既存の bytes へ戻すことを試み、戻せなかったことも示す。設置のロックが残ったときはそのパスを示す。中断された設置も、同じ保存の再試行で補える。本文とアカウント設定は別の保存であり、後の失敗でも設置済みの資材は残し、成功とは出さない。
- **R-9 保存先の一致** — 本文の保存先は作業ディレクトリの欄である。オンの設置で `--cd`／`-C` が別の実フォルダーを指すときは、保存先が一致しない理由を示して中止する。そのフォルダーを作業ディレクトリの欄に書き、オプションを外してから保存する。

## 適用範囲

- 種別 `Codex CLI` のアカウントの保存で行う読み込み役の設置と承認。キャラクターの選び方と届け方は [Codex のキャラ選択](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-character.md) が持つ。

## 合格条件

- **R-2** — ネットに繋がない環境でオンで保存すると、loader と専用 hook が置かれ、選んだ本文が届く。
- **R-3** — 同梱版から書き換えた helper は承認されない。
- **R-4** — 既存の `projects` の表の表記とその他のフィールドが残り、`trust_level` だけが変わる。
- **R-5** — ホームの cwd の席で、user 全体の `hooks.json` が変わらない。
- **R-7** — 明示の `output_style=false` と、style フォルダーの暗黙の既定は書き換わらない。
- **R-8** — 遅い書き込みが失敗すると config が元の bytes に戻り、新しく置いた helper が消える。

## 確認方法

- **R-1** — `sidecar/test/codex-account-default.test.mjs` の各テスト、`tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」。
- **R-2**・**R-3** — `sidecar/test/codex-style-setup.test.mjs`「native isolated on-save preserves config and hooks, approves exact project/home loader and delivers selected body」「approval rejects modified bundled bytes, foreign commands/sources and session flag index collisions」。`mcp-config` の `approval_hash_pins_preserved_newline_snapshot_and_rejects_other_changes`、`clean_offline_install_preserves_siblings_after_body_save_and_retries`。
- **R-4** — `sidecar/test/codex-style-setup.test.mjs`「trust edits preserve existing project spelling and target only trust_level leaves」。
- **R-5** — `mcp-config` の `home_uses_encoded_process_hook_without_global_registration_and_preserves_arguments`、`migration_removes_only_exact_previously_bundled_home_handler`。
- **R-6** — `sidecar/test/codex-style.test.mjs`「seat off suppresses only style keys without executing a broken loader; on never silently drops style」。
- **R-7** — `mcp-config` の `explicit_shared_off_and_implicit_folder_default_are_not_rewritten`、`existing_liplus_hooks_and_config_are_preserved_byte_for_byte`。
- **R-8** — `mcp-config` の `rejects_foreign_and_invalid_files_without_changing_any_bytes`、`late_write_failure_restores_config_and_removes_new_helper`。
- **R-9** — `src-tauri` の `style_setup_refuses_a_different_effective_directory_before_writing`。

## 実現

- [crates/mcp-config/src/codex/style_setup.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/codex/style_setup.rs) — 設置、selector、ホームの process hook
- [crates/mcp-config/assets/](https://github.com/Liplus-Project/pullcept/tree/main/crates/mcp-config/assets) — 同梱の loader
- [sidecar/src/codex-style-setup.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/codex-style-setup.mjs) — native API での承認とフォルダーの信頼
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 「Codex output-style」の欄と保存
