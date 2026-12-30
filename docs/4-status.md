# 実装状況

> このページの内容は、[機能ごとの要求仕様](https://github.com/Liplus-Project/pullcept/tree/main/docs/requirements)の「確認方法」と「適用範囲」、判断の理由のページへ移した。ここには行き先の案内だけを残す。
>
> - 縮める前の全文: [4-status.md（2026-12-30 時点）](https://github.com/Liplus-Project/pullcept/blob/0089459d1d4883f4cfd6f6b3d7bb0d202eae193b/docs/4-status.md)
> - 一行ごとの行き先と、移さなかった物の理由: [突き合わせの一覧](https://github.com/Liplus-Project/pullcept/issues/808#issuecomment-8183922221)

| 旧ページの節 | 主な行き先 |
|---|---|
| 手の空いている席へのハートビート（#683） | [ハートビート](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/heartbeat.md) |
| 部屋のログを SQLite にする（#687） | [部屋のログ](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-log.md)、[トピック](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/topics.md) |
| Codex の席の rollout が別のファイルに続いたとき（#598） | [Codex の席の rollout](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-rollout.md)、[起動とアカウントの判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/account-decisions.md) |
| Codex の席の `/hooks` の保存（#596） | [席の関所](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-seat-gateway.md)、[起動とアカウントの判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/account-decisions.md) |
| Codex の席の `/hooks`（#587） | [席の関所](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-seat-gateway.md)、[起動とアカウントの判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/account-decisions.md) |
| 自分で終わったセッションを観測する（#130） | [診断面](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/terminal-pane.md)、[画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md) |
| Codex の席の再開の判断を記録する（#405） | [Codex の席の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-usage-limit.md) |
| 利用上限の解除後の再開の指示をアカウントごとに切れる（#475） | [再開の指示を切る](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/resume-notice.md) |
| Codex の席の預かりを外す（#403） | [Codex の席の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-usage-limit.md)、[起動とアカウントの判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/account-decisions.md) |
| Claude の親の自動再開を簡素にし、預かりを外す（#401） | [解除予定時刻の再開の指示](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-resume.md)、[起動とアカウントの判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/account-decisions.md) |
| 席が自分の利用上限を読む（#364） | [席の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-usage.md) |
| 入力欄をコードを書けるエディターにする（#354） | [入力欄](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/composer.md)、[第三者のライセンス表記](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/third-party-notices.md) |
| コードの枠の言語名と、Enter で枠を抜けること（#352） | [発言の描画](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/post-rendering.md)、[画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md) |
| 三つのバッククォートで囲んだ部分をコードの枠で出す（#348） | [発言の描画](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/post-rendering.md) |
| 解除予定時刻に Claude の親の再開を試す（#357） | [解除予定時刻の再開の指示](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-resume.md)、[利用上限の知らせの移行](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/limit-notice-migration.md)、[Claude Code の親の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-usage-limit.md) |
| 許可待ちの席に投稿を預ける（#346） | [許可の確認](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/permission-prompts.md)、[画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md) |
| 部屋から許可に答える（#336） | [許可の確認](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/permission-prompts.md)、[画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md)、[Claude Code の席の hook](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-hooks.md) |
| Claude Code の席の様子（#331） | [席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md)、[Claude Code の席の hook](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-hooks.md)、[起動とアカウントの判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/account-decisions.md) |
| Codex CLI の検証範囲（#272） | [Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md)、[起動とアカウントの判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/account-decisions.md)、[Codex のキャラ選択](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-character.md) |
| Codex の app-server 方式の検証範囲（#299） | [Codex の席を app-server 経由で起動する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-app-server.md)、[起動とアカウントの判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/account-decisions.md)、[Codex の席へスマホから接続する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-remote-control.md) |
| Claude Code の席の待機（#781） | [席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md)、[Claude Code の席の hook](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-hooks.md)、[画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md) |
| Codex の app-server の席の待機（#329） | [席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md)、[画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md) |
| Codex の app-server の席の様子（#326） | [席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md)、[起動とアカウントの判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/account-decisions.md) |
| Codex の席への部屋の一文（#301） | [部屋の道具の名を起動時に渡す](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-tool-prompt.md)、[Codex の席を app-server 経由で起動する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-app-server.md)、[起動とアカウントの判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/account-decisions.md) |
| キャラクターの本文の欄（#100） | [キャラクターの本文の編集](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/character-file.md)、[アカウントの窓の見た目](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-dialog-view.md) |
| 実装済み | [機能ごとの要求仕様](https://github.com/Liplus-Project/pullcept/tree/main/docs/requirements)の「要求」と「確認方法」 |
| 実機で確認済み | [機能ごとの要求仕様](https://github.com/Liplus-Project/pullcept/tree/main/docs/requirements)の「確認方法」と、判断の理由のページ |
| 未実装 | [機能ごとの要求仕様](https://github.com/Liplus-Project/pullcept/tree/main/docs/requirements)の「適用範囲」と「確認方法」。残っている確認は[一覧](https://github.com/Liplus-Project/pullcept/issues/808#issuecomment-8183922221)の「今も残っていて、issue の無い物」 |
| 永続作業・判断待ち・MCP 観測（#493、#559） | [作業記録と判断待ち](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/work-status.md)、[参加者の作業と判断待ち](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/participant-details.md)、[アカウントから読み込み役を用意する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-style-setup.md) |
