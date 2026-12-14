# Claude Code の席のキャラクター

## 目的

席が誰として喋るかをアカウントの属性として持ち、二つのアカウントが一つの作業ディレクトリを共有しても、それぞれが自分のキャラクターで立つようにする。共有したディレクトリにアカウントごとのファイルを増やさない。

## 要求

- **R-1 値は style の名前** — キャラクターの値は、作業ディレクトリの `.claude/output-styles/` に在る output style の frontmatter の `name:` であり、ファイル名ではない。
- **R-2 起動の行で選ぶ** — 選択は起動の行の `--settings` の JSON に `outputStyle` として載せて行う。アカウントごとの設定ファイルを書き出さず、作業ディレクトリの `settings.json` も書き換えない。作業ディレクトリの既定はそのまま残り、アカウントの選択だけがその上に重なる。
- **R-3 空欄は宣言なし** — 前後の空白を除いて空の値は宣言しないことであり、`outputStyle` を載せずに起動して作業ディレクトリの既定で立つ（`--settings` そのものは部屋の登録の承認のために載る）。空の `outputStyle` は載せない。
- **R-4 `--append-system-prompt` では渡さない** — キャラクターは system prompt へ流し込む形では渡さない。Li+ がキャラクターの設定を「output style のファイルが在り、かつ settings で `outputStyle` が有効」と読むためである。
- **R-5 欄で持つ** — キャラクターはアカウントの窓の「キャラクター」の項目の欄で持つ。起動オプションに自分の `--settings` を書いたアカウントにキャラクターも宣言されていれば、保存を拒み、起動も拒む（[起動オプション](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/launch-options.md) R-4）。
- **R-6 載せられない名前** — 起動の行に載せられる文字（`line_safe_text`：ASCII の英数字・空白・`/ : . _ -`）に収まらない名前は、宣言されなかったものとして扱う。`outputStyle` を載せずに起動し、起動は止めない。窓はそのことを保存の前に言う（[起動の行に載せられない値](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/launch-field-check.md) R-3）。
- **R-7 人は持たない** — 種別 `admin` のアカウントはこの欄を持たない。

## 適用範囲

- 種別 `Claude Code` と `CLI（汎用）` の席のキャラクター。種別 `Codex CLI` の席のキャラクターは [Codex のキャラ選択](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-character.md) が持つ。キャラクターの本文の編集は [キャラクターの本文の編集](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/character-file.md) が持つ。

## 合格条件

- **R-2** — キャラクターを宣言したアカウントの起動の行の `--settings` に `outputStyle` がその名前で載り、作業ディレクトリに新しいファイルが増えない。
- **R-3** — キャラクター欄が空白だけのアカウントの `--settings` に `outputStyle` が無い。
- **R-5** — キャラクターを持つアカウントの起動オプションに `--settings` を書いて保存すると、理由が出て保存されない。
- **R-6** — 名前に `&` を含むキャラクターのアカウントは起動し、`--settings` に `outputStyle` が無い。

## 確認方法

- **R-1**・**R-2** — `mcp-config` の `a_declared_character_rides_in_settings_json`、`one_line_carries_the_room_and_the_character_together`。
- **R-3** — `mcp-config` の `a_blank_character_is_not_an_empty_style`。
- **R-4** — `src-tauri` の `claude_requirements_tests::a_launch_hands_its_values_over_in_the_environment_and_its_character_only_in_settings`。
- **R-5** — `mcp-config` の `settings_written_by_hand_is_visible_to_the_caller`（起動の拒否の判定）。窓での保存の拒否は `tests/account-requirements.browser.test.mjs`「claude-character R-5 and R-7: the character is an account's field, refused beside a --settings of its own, and an admin has none」。
- **R-6** — `mcp-config` の `a_character_the_line_cannot_carry_is_not_carried_and_the_launch_stands`。
- **R-7** — `tests/account-requirements.browser.test.mjs`「claude-character R-5 and R-7: the character is an account's field, refused beside a --settings of its own, and an admin has none」。

## 実現

- [crates/mcp-config/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/mcp-config/src/lib.rs) — `--settings` の組み立て（`settings_launch_args`）、宣言の読み方（`declared_character`）
- [src-tauri/src/session.rs](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/src/session.rs) — `--settings` との併記の拒否
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — キャラクターの欄、保存の拒否
