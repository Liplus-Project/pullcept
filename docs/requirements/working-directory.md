# 作業ディレクトリ

## 目的

セッションを、その人が画面で見て選んだディレクトリでだけ起動する。アプリのプロセスがたまたま居た場所でセッションを起動しない。

## 要求

- **R-1 アカウントの属性** — 作業ディレクトリはアカウントの属性であり、アカウントの窓で表示・変更する。
- **R-2 暗黙に補わない** — 作業ディレクトリが未設定のアカウントの起動は拒み、理由を状況行に出して、そのアカウントの窓を開く。アプリのプロセスの cwd へ暗黙に戻さない。
- **R-3 ホームは prefill** — 新しいアカウントの窓にはホームディレクトリを prefill する。これは既定値ではなく、画面に出したうえで人が保存するものである。

## 適用範囲

- このアプリが起動するすべての席（Claude Code・Codex CLI・汎用 CLI）の作業ディレクトリ。Codex の `-C`／`--cd` による有効 cwd の解決は [Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md) R-5 が持つ。

## 合格条件

- **R-2** — 作業ディレクトリの空なアカウントの ▶ を押すと、起動せずに「作業ディレクトリがありません」と出て、アカウントの窓が開く。
- **R-3** — 新しいアカウントの窓の作業ディレクトリの欄にホームディレクトリが入っている。

## 確認方法

- **R-1**〜**R-3** — `tests/account-requirements.browser.test.mjs`「working-directory R-1 to R-3: the directory is the account's own, edited in its form; a new form shows home to be saved; without one the launch is refused and the form opened」。R-2 のアプリの側の拒否は `src-tauri` の `claude_requirements_tests::a_launch_that_cannot_stand_is_refused_by_name_before_the_seat_is_taken`。

## 実現

- [src/session-controller.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/session-controller.ts) — 起動の前の判定
- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 欄と prefill
