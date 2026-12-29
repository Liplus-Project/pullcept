# アカウントの構成

アカウントの値がどこに置かれ、どの部品が読み書きし、席の台帳と画面がどう繋がるかをまとめる。各機能が何を満たすかは `docs/requirements/` の各ページが持つ。起動の行の組み立ては [席の起動の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/seat-launch-architecture.md) が持つ。

## 値の置き場

| 値 | 置き場 | 書く部品 |
|---|---|---|
| アカウントの一覧（id・名前・種別・色・コマンド・起動オプション・作業ディレクトリ・キャラクター・再開コマンド・環境変数・画像の有無・各スイッチ） | アプリのデータ置き場の `config.json` の `accounts` | `config.rs`（`save_config`） |
| 環境変数の値 | 同上。名前は平文、値は `dpapi:` に続く暗号文 | `account-env`（`settle`・`seal`） |
| 画像 | アプリのデータ置き場の `avatars/<id>.png`（128×128 の PNG） | `config.rs`（`save_account_avatar`） |
| キャラクターの本文 | 作業ディレクトリの `<.claude\|.codex>/output-styles/<キャラクター>.md` | `character-file` |
| どのアカウントが画面の本人か | 画面の `localStorage` の `pullcept.local-account` | `src/screen/participants.ts` |
| 席の台帳 | アプリのメモリ（再起動を越えない） | `session.rs`（`RoomSeats`） |

キャラクターの選択（Claude Code の席）と環境変数は、起動の行とプロセスの環境で渡し、作業ディレクトリにファイルを書き出さない。

## 読み込みの順序

```
config.json（無ければ既定のアカウント一つ）
  └─ JSON の上で種別を移す（migrate_account_kinds：tabs/accounts、ai か種別なし → 起動コマンドから）
  └─ mcp-servers.json のエントリにアカウントを補う（migrate_accounts）
  └─ 型の付いた設定へ（user → admin、欠けた欄は既定）
画面
  └─ 本人のアカウントを探す（無ければ admin を作って保存）
  └─ 席の台帳を読み、端末の無い席へ繋ぎ直す（adoptSeats）
```

## 保存の順序

アカウントの窓の保存は、拒める判定（名前・種別・`--settings` とキャラクター・環境変数の封）を先に済ませ、別のファイルの書き込み（読み込み役の設置、キャラクターの本文、画像）を行ってから、最後に `config.json` を書く。途中で失敗すれば一覧へ確定しない。

## 機能と部品の対応

| 機能 | アプリ（src-tauri） | crate | 画面（src） |
|---|---|---|---|
| [アカウント](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/accounts.md) | `config/account.rs`・`session.rs` | `mcp-config`（`Cli`） | `account-dialog.ts`・`screen/participants.ts` |
| [部屋の道具の名を起動時に渡す](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-tool-prompt.md) | `session.rs` | `mcp-config` | — |
| [Claude Code の席のキャラクター](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-character.md) | `session.rs` | `mcp-config` | `account-dialog.ts` |
| [キャラクターの本文の編集](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/character-file.md) | `character_editor.rs` | `character-file` | `account-dialog.ts` |
| [アカウントの環境変数](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-env.md) | `config.rs`・`pty.rs`・`lib.rs` | `account-env`・`mcp-config` | `account-dialog.ts` |
| [起動の行に載せられない値](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/launch-field-check.md) | `session.rs` | `mcp-config` | `account-dialog.ts` |
| [アカウントの画像](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-avatar.md) | `config.rs` | — | `account-dialog.ts` |
| [アカウントの削除](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-delete.md) | — | — | `account-dialog.ts` |
| [アカウントの席と繋ぎ直し](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-seats.md) | `session.rs` | — | `session-controller.ts` |
| [既存設定からの移行](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/config-migration.md) | `config.rs`・`config/account.rs` | `mcp-config`・`mcp-servers` | — |

`src-tauri` の単体テストは、名前に `requirements_tests::` を含むもの（`scripts/test-tauri-codex.mjs`、CI の「Test the native Codex seat requirements」）と `activity_probe.rs` のもの（CI の「Test activity probe bounds and process locking」）だけが CI で走る。それ以外のアカウントの判断で CI で確かめるものは crate（`mcp-config`・`account-env`・`character-file`・`mcp-servers`）と画面のテストに置く（[開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)）。
