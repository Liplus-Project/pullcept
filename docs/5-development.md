# 開発・テスト・配布

> このページの内容は、[開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)、[開発と配布の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/development-decisions.md)、[機能ごとの要求仕様](https://github.com/Liplus-Project/pullcept/tree/main/docs/requirements)へ移した。ここには行き先の案内だけを残す。
>
> - 縮める前の全文: [5-development.md（2026-12-30 時点）](https://github.com/Liplus-Project/pullcept/blob/0089459d1d4883f4cfd6f6b3d7bb0d202eae193b/docs/5-development.md)
> - 一行ごとの行き先と、移さなかった物の理由: [突き合わせの一覧](https://github.com/Liplus-Project/pullcept/issues/812#issuecomment-8184499680)

| 旧ページの節 | 主な行き先 |
|---|---|
| フロントエンドの責務（#379） | [開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md) |
| Codex の再現チェック（#272） | [開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)、[Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md)、[部屋の作法と署名](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-etiquette.md) |
| テストの配置：HTML プレビューの境界試験（#436） | [開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)、[HTML のプレビュー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/html-preview.md)、[画面の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/screen-architecture.md) |
| テストの配置：crate と置き場 | [開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)、[開発と配布の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/development-decisions.md)、[部屋の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/room-decisions.md)、[第三者のライセンス表記](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/third-party-notices.md) |
| テストの配置：Rust と CI | [CI と配布のビルド](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/ci-cd.md)、[トピック](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/topics.md)、[webhook の通知](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/webhook-notification.md)、[診断面](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/terminal-pane.md) |
| テストの配置：画面の要求の試験（#676） | [開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)、[タイトルバー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/titlebar.md) |
| 往復が成立しないときの切り分け | [開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)「往復が成立しないときの切り分け」 |
| 配布 | [CI と配布のビルド](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/ci-cd.md)。配布の段階の記述は、channel を使わなくなって外れた |
| アプリのアイコン | [アプリのアイコン](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/app-icon.md)、[画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md)、[開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md) |
| 窓の枠は画面が描き、題は残す（#252） | [画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md)、[画面の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/screen-architecture.md)、[タイトルバー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/titlebar.md) |
| アプリの command の権限（#449） | [画面の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/screen-architecture.md)、[画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md) |
| 開発環境とビルド手順 | [README](https://github.com/Liplus-Project/pullcept/blob/main/README.md)、[開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)「依存とビルドの手当て」 |
| `@xterm/addon-webgl` へのパッチ（#278） | [開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)、[開発と配布の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/development-decisions.md)、[診断面](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/terminal-pane.md) |
| `src-tauri/Cargo.toml` の改行（#262） | [開発と配布の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/development-decisions.md)、[開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md) |
| Native relay の回帰境界（#419） | [席の関所](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-seat-gateway.md)、[Codex の席へスマホから接続する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-remote-control.md)、[共通の Codex 接続](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-shared-backend.md) |
| 専用 SQLite 保存先の回帰（#426） | [起動とアカウントの判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/account-decisions.md) |
