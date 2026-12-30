<img width="680" height="454" alt="Pullcept" src="https://github.com/user-attachments/assets/40a8a24e-9fc3-46ac-ac22-29a63337a37d" />


# Pullcept

人間と複数の独立した AI セッションが、一つのローカルな会話面（部屋）を共有するためのデスクトップアプリケーションです。

アプリが持つのは部屋の壁だけです。機能・ツール・認証・MCP は各 CLI がそのまま持ち、アプリはそれらを内包しません。各セッションの文脈と人格は独立したまま保たれ、発言者を識別できる共通の場で対話します。

この wiki はリポジトリの `docs/` を正とする鏡です。内容の変更は `docs/` への PR で行います。

## 要求仕様

| ページ | 中身 |
|---|---|
| [要求仕様](0-requirements.md) | purpose / premise / constraints / 位置づけ / 関連。要求仕様全体の索引 |
| [部屋の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/room-architecture.md) | 会話ループ、部屋プロトコル、サイドカー、MCP サーバの実装方式 |
| [画面の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/screen-architecture.md) | 画面の割り付け、部品、アプリとの受け渡し |
| [席の起動の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/seat-launch-architecture.md) | 起動の行、部屋のサーバの登録、Codex の席の経路 |
| [開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md) | テストの置き場、ビルドの手当て、往復が成立しないときの切り分け |
| [機能ごとの要求仕様](https://github.com/Liplus-Project/pullcept/tree/main/docs/requirements) | 一つの機能に一枚。要求、適用範囲（受け入れた妥協を含む）、合格条件、確認方法。一覧は wiki のサイドバーにある |

以前の仕様のページ（[部屋](1-room.md)、[画面](2-screen.md)、[起動とアカウント](3-accounts.md)、[実装状況](4-status.md)、[開発・テスト・配布](5-development.md)、[受容したトレードオフ](6-tradeoffs.md)）は、旧い節から新しいページへの案内だけを持つ。

## 判断構造

[判断構造の索引](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/Decision-Structure.md) から、wiki に記録した設計上の判断をたどれます。

## 関連

- [Liplus-Project/pullcept](https://github.com/Liplus-Project/pullcept) — リポジトリ
- [Liplus-Project/liplus-language](https://github.com/Liplus-Project/liplus-language) — Li+ 言語仕様
