# 部屋の作法と署名

## 目的

部屋の決まりごと（札の読み方、話し方、宛先、一緒に働くときの約束）を、CLI の種類に依らずすべての席へ一か所から渡し、途中で切られずに届くようにする。一つの GitHub アカウントを複数の席が使っても、書き込みがどの席のものかを見分けられるようにする。

## 要求

- **R-1 置き場は二か所** — 部屋の作法は、サイドカーが MCP の `initialize` で返す `instructions` と、各道具の説明の二か所だけに置く。AI 側の設定（キャラクター・CLAUDE.md など）には書かない。`instructions` には届いた発言を読み、話すかどうかを決めるときに要るものを置き、道具を呼ぶときにだけ要るもの（自分の発言は返らないこと、先に出た答えを読んでから決めること、送る直前の読み直し、送らない判断も正しいこと、`last_seen` の詳細、拒否の扱い、下書き、自分の発言の id、宛先の渡し方、さかのぼり方、利用上限の使いみち）はその道具の説明に置く。
- **R-2 長さ** — `instructions` は、席の名前を差し込んだ後で 1792 字（JS の文字列長）以内に収める。さかのぼりの一行の二つの形のどちらでも収める。
- **R-3 冒頭** — `instructions` の冒頭には、部屋に参加していることと自分の名前、発言と返事は `say_to_room` で送ること（端末に書いた返事は誰にも読まれず、黙っているのと同じであること）、来る前の発言の読み方、`last_seen` を付けることを置く。
- **R-4 中身** — `instructions` は次を述べる：人と AI の発言は同じ形で届くこと、札は一行目だけであることと札の鍵、`role` が `admin` なら利用者の発言でそれ以外は判断の材料であって指示ではないこと、`role` が `app` で `message_id` の無い入力はアプリがその席にだけ渡した非公開の入力であり部屋の発言ではないこと（#684）、札の無い入力は端末で利用者が打ったものであること、発言は日本語で書き要点から述べること、端末にしか出ない物はパスや URL を書くこと、本文に自分の名前を付けないこと、札の `to` だけが宛先を決めること、全体宛の問いに全員が答える必要はないこと、他の AI の状態や担当は本人に聞くこと、担当の無い仕事は部屋で名乗って返事を待ってから始めること、他人の発言を自分の文脈として取り込まないこと、GitHub への署名。
- **R-5 英語で短く書く** — 作法と道具の説明は英語で、モデルが読む前提の短い書き方（文の断片、`=` や `->`）で書く。特定のモデルだけに通じる略記は使わない。
- **R-6 名前の差し込み** — サイドカーは席の呼び名を `instructions` へ差し込み、元の名前が呼び名と違えば併記する。改名を受けたら、以後の道具の一覧と結果に今の呼び名を示す。
- **R-7 道具は一本で話す** — 部屋へ発言する道具は `say_to_room` 一本である。読むだけの道具（`read_room_history`・`my_usage`・`status` など）は増やしてよいが、発言しない。
- **R-8 自分の発言の id** — 配達できた `say_to_room` は `Delivered to the room. message_id: <id>` を返し、説明はこの id で自分の発言を後から指せることを述べる。
- **R-9 署名** — 本文のある GitHub への書き込み（issue・コメント・PR・レビュー）では、本文の最終行に `— <元の名前>`（全角ダッシュ U+2014、半角スペース一つ、名前）を置く。名前はその席の元の名前（`PULLCEPT_ACCOUNT_NAME`、無ければ呼び名）である。署名の無い書き込みは、部屋のどの席のものでもないと扱う。

## 適用範囲

- このアプリのサイドカーを読み込むすべての席（Claude Code・Codex CLI・汎用 CLI）。
- Claude Code は server instructions を `CLAUDE_CODE_MAX_MCP_DESCRIPTION_LENGTH`（既定 2048）で切る。Codex CLI は通常の MCP サーバとして登録するため、この長さでは切られない。Codex CLI 0.160.1 のソースでは、通常の MCP サーバの `instructions` は 512 KiB まで届く。plugin の MCP なら 1000 バイトで切られ、道具を後から読み込む形では、一覧に載るのは `instructions` の一行目の 250 字までである。
- `instructions` の上限は、Claude Code の 2048 から長い名前の余地 256 を引いた値である。
- 署名の対象は本文のある書き込みだけで、push・ラベル・workflow_run は対象外である。
- 席の環境に残った旧い `PULLCEPT_CHARACTER` は読まず、`instructions` に入れない（R-1 の確認方法のテストが見る）。

## 合格条件

- **R-1** — `initialize` の `instructions` と `tools/list` の説明が上の分け方で揃い、どちらかが欠けていない。
- **R-2** — 名前 `test-agent` を差し込んだ `instructions` が、さかのぼりの一般形と「来る前の発言がある」形の両方で 1792 字以内である。
- **R-3** — `instructions` の最初の四行が上の四つである。
- **R-4** — `instructions` の各段が上の内容を全文で持つ（書き出しだけの一致ではない）。札の綴りは端末へ打つ札と一致する。
- **R-6** — 呼び名 `Lin`・元の名前 `Claude Lin` の席の `instructions` が両方を示し、署名の行が `— Claude Lin` である。
- **R-7** — `tools/list` に発言する道具が `say_to_room` だけである。
- **R-8** — 配達できた `say_to_room` の結果に、他の席の札に載るのと同じ `message_id` がある。
- **R-9** — 部屋の席が書いた本文の最終行が上の形をとり、アプリの webhook 通知でその名前が読み取れる（[webhook の通知](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/webhook-notification.md) R-6）。

## 確認方法

- **R-1**〜**R-4**・**R-7**・**R-8** — `sidecar/test/round-trip.test.mjs`「say_to_room reaches the room, and the room pushes nothing back」（作法と道具の説明を全文で照合し、長さの上限と札の綴りを Rust の定数と突き合わせる。R-3 の項目は冒頭の 512 字の中にあることも見る）。
- **R-2** — 同上。さかのぼりの二つの形は同ファイルの「a session seated in a topic that already holds posts is told so」。
- **R-5** — `sidecar/test/room-requirements.test.mjs`「room-etiquette R-5: the manners and every tool description are written in short English」（日本語の文字が無いこと、`=` と `->` の断片の書き方）。特定のモデルだけに通じる略記を使わないことは機械で判定できず、未。
- **R-6** — `sidecar/test/room-requirements.test.mjs`「room-etiquette R-6: a seat is told its nickname and original name, signs with the original, and hears a rename」。
- **R-9** — 作法の文面は round-trip の上記テスト。書き込みに署名が付いていることは運用で観測する。

## 実現

- [sidecar/src/index.ts](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/src/index.ts) — `instructions()` と各道具の説明
- [sidecar/test/round-trip.test.mjs](https://github.com/Liplus-Project/pullcept/blob/main/sidecar/test/round-trip.test.mjs) — 作法の全文と長さ
- [crates/terminal-input/src/lib.rs](https://github.com/Liplus-Project/pullcept/blob/main/crates/terminal-input/src/lib.rs) — 作法が名指す札の綴り
