# アカウントの一覧

## 目的

会話面の右に、部屋に居る参加者とこのアプリのアカウントを一つのリストにして並べ、誰が居るか・その相手に何ができるか・そのセッションがいま何を使っているかに一か所で答える。

## 要求

- **R-1 見出し** — 右の面の見出しは「アカウント」であり、読み上げの名前（`aria-label`）も同じ語である。リストが空（名簿とアカウント一覧の両方が空）のときは「参加者なし」と出す。
- **R-2 一つのリスト** — 部屋の名簿とアカウント一覧を、アカウント id で突き合わせて一つのリストにする。名前では突き合わせない。起動していないアカウントも最初から並ぶ。
- **R-3 種別で分ける** — リストは種別で分かれ、見出しが種別名と件数を示す（`admin — 1` の形）。並びは `admin`、`Claude Code`、`Codex CLI`、`CLI`、`MCP`、ゲストである。アカウントを持たない接続は「ゲスト」に入る。種別は作成時の宣言で決め、接続の種類から推測しない。誰も居ない種別の見出しは描かない。
- **R-4 MCP の行** — `mcp` アカウントの行は部屋の名簿ではなくサーバの実行状態を読む。実行中なら行を薄くせず、何も言わない。それ以外は行を薄くし、note が状態を言う（起動中・終了・起動失敗・未起動・停止（手で止めた）・未登録（ファイルにエントリが無い））。「終了」と「起動失敗」の `title` はその実行が終わった理由である。
- **R-5 行の見え方** — 名前はその参加者の色で出す。部屋に居ない行は色を保ったまま、呼称・元の名前・丸印を不透明度 0.35 で薄くする（開始とメニューの操作は薄くしない）。名前の前に会話面と同じ関数で描いた丸印を置く（アカウントの画像があれば画像、無ければ頭文字。部屋に居る行は席が宣言したアカウント、居ない行はリストのアカウントで引く。画像は会話面が読み込んだものを使い回す）。丸印の直径は会話面の文字サイズの 2.31 倍、頭文字は 1.2375 倍であり、会話面の丸印の 1/1.15 になる。パネルの文字・行・操作は UI 全体の軸のままである。
- **R-6 呼称と元の名前** — 行は上段に呼称（ニックネーム）、下段に元の名前を出す。呼称が未設定なら名前を一度だけ出す。
- **R-7 補足の語** — 名前の隣の note は、この画面の本人なら「（あなた）」、プロセスが在って部屋の名簿にまだ現れていないなら「起動中」、席の無いアカウントなら「未起動」、セッションが終了して出力だけ残っているなら「終了」、直前の起動が失敗したなら「起動失敗」（理由は `title`、全文は状況行）である。走っているセッションには [席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md) の語が出る。「起動中」の判定はプロセスの生死で行い、部屋の名簿では行わない。走っているのに部屋に居ない行は、起動の直後でも、一度部屋に入った後に接続を失った場合でも「起動中」と出る。起動失敗の記録は、そのアカウントの開始が次に押された時点で消える。
- **R-8 状態の札** — 状態を言う語は角の丸い札に入れる。「考え中…」「出力中」と仕事の語は `--ok`、「起動失敗」は `--danger`、それ以外（未起動・起動中・終了・待機・制限中・停止・未登録など）は `--muted` の札である。「（あなた）」は札にしない。札は縮まず、桁が足りなければ名前の側が省略される。
- **R-9 行の操作の列** — 名前の後ろに二列を置き、列は行の状態で動かない。一列目は開始 ▶ または終了 ■、二列目はメニュー `⋯`（アカウントを持つ行には常に出る）。列は中身の有無に依らず幅を持つ（`admin` と `mcp` の行は一列目が空）。操作は線画で描き、語は `aria-label` と `title` に入る。ボタンの寸法は固定する。
- **R-10 開始と終了** — 開始 ▶ は、起動する種別（`Claude Code`・`Codex CLI`・`CLI`）のアカウントの行で、セッションが走っていないときに出る。押してから起動が返るまでは押せない状態で残る。終了 ■ は、終了できるセッションを持つ行（起動が id を返した後）に、開始と同じ場所に出て、開始と同じ色で描く。開始は確認を挟まない。終了はメニューの「終了」と同じ確認のダイアログを開き、押しただけでは止めない（[診断面](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/terminal-pane.md) R-11）。
- **R-11 メニュー** — 行を右クリックするか、`⋯`・焦点のあるボタンでのコンテキストメニューキー・`Shift`+`F10` でそのアカウントのメニューが開く。項目は「端末を開く」「スマホから接続」（走っている `Codex CLI` の席だけ、[Codex の席へスマホから接続する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-remote-control.md) R-2）「編集」「色を変える」と、区切り線の下の最後に「開始」または「終了」である。使えない項目は出さない（「端末を開く」はこのトピックに端末を持つ行だけ、「開始」は起動する種別で走っていない行だけ、「終了」は終了できるセッションを持つ行だけ。起動が返るまでは開始も終了も区切り線も出ない）。アカウントを持たない行にはメニューが無い。「終了」だけは語も線画も `--danger` で描く。
- **R-12 メニューの項目の働き** — 「端末を開く」はその端末を選び、診断面を開き、端末へ焦点を移す。「編集」はアカウントの窓を開く。「色を変える」はアカウントの窓を「色」の欄で開き、項目の頭にはそのアカウントの今の色の点を置く。項目は選ばれた時点の状態で動き、開いている間にセッションが終わっていれば「終了」は何もしない。
- **R-13 メニューの作法** — 上下の矢印で移り、`Home` / `End` で端へ飛び、`Escape` と `Tab` で閉じて `⋯` へ焦点を戻す。外を押す、`⋯` をもう一度押す、パネルのスクロール、窓の大きさの変化、窓が焦点を失う、で閉じる。部屋と端末のスクロールでは閉じない。開いている間 `⋯` は `--selected` で塗る。開閉では行を描き直さず、`aria-expanded` だけを書き換える。項目は枠も地も持たない線画と語で、カーソルか焦点の下でだけ `--hover` が出る。項目を入れる箱は、宛先の候補と同じく地 `--bg`・枠 `--line`・影で描く。
- **R-14 宛先の候補は名簿から** — 宛先の候補の出所は部屋の名簿だけであり、画面側に第二の一覧を持たない。部屋に居ない行は宛先の候補に出ない。
- **R-15 件数のバッジ** — 名前と状態の間、状態のすぐ左に、数字だけの小さな角丸のバッジを置く。AI と人間は未完了の TODO の総数（判断待ち＋作業）を示し、判断待ちは追加した者と答える人間の両方の行で数える（一つの行では同じ記録を一度だけ数える）。MCP は観測済みの正確な未処理の総数を示す。0 と不明は出さない。画面用の `topic_status` の全件から数え、要約や部分の一覧から推し量らない。トピックの変更・取得の失敗で古い数を消し、作業の出来事・MCP の出来事・定期の更新で全行へ反映する。狭い幅では名前を省略して重なりを防ぐ。
- **R-16 起動はこの行から** — どのアカウントを起動するかは押された行が答え、会話面の上などにアカウントを選んで起動する別の行（ランチャ）を置かない。アカウントを作る `＋` は、この面の見出し「アカウント」の隣に置く（`aria-label` と `title` は「アカウントを追加」）。

## 適用範囲

- 右の面のリスト。選んだ参加者の状態・作業・詳細の欄は [参加者の作業と判断待ち](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/participant-details.md)、セッションの値と使用率は [セッションの値と使用率](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/session-facts.md) が持つ。
- アカウントの作成・編集・削除の窓の中身はこのページの外である。

## 合格条件

- **R-2** — 二つのアカウントが同じ名前でも、それぞれの行が正しいセッションを指す。
- **R-3** — 見出しが `AI` の種別ごとに分かれ、件数が合う。
- **R-4** — 手で止めた MCP サーバの行に「停止」と出る。
- **R-5** — 起動していないアカウントの行が色を保ったまま薄く、▶ は薄くない。
- **R-7** — CLI が起動して部屋に繋ぐ前の間、行が「未起動」に落ちず「起動中」と出る。
- **R-10** — ▶ を押すと確認なしに起動し、同じ場所に ■ が出る。■ を押すと確認のダイアログが出る。
- **R-11** — 走っていない行のメニューの一番下が「開始」、走っている行では「終了」である。`admin` の行には「開始」が出ない。
- **R-13** — メニューを Escape で閉じた直後に `⋯` を一回押すと開く。
- **R-15** — 判断待ちと作業が合わせて 3 件ある人の行に「3」と出て、0 件の行には出ない。
- **R-16** — 会話面の上にアカウントの選択の欄が無く、`＋` が「アカウント」の見出しの隣に在る。

## 確認方法

- **R-1** — `tests/account-panel.browser.test.mjs`「account-panel R-1: …」。
- **R-2** — `tests/account-panel.browser.test.mjs`「account-panel R-2: …」。
- **R-3** — `tests/account-panel.browser.test.mjs`「account-panel R-3: …」。
- **R-4** — `tests/account-panel.browser.test.mjs`「account-panel R-4: …」。
- **R-5** — `tests/account-panel.browser.test.mjs`「account-panel R-5: …」。
- **R-6** — `sidecar/test/nickname-ui.test.mjs`「awaiting replies follows addressing nickname and drops renamed/disconnected call-names」（呼称で読むこと）。上下段の表示は `tests/account-panel.browser.test.mjs`「account-panel R-6: …」。
- **R-7** — `tests/account-panel.browser.test.mjs`「account-panel R-7: …」。行の制御全体は `tests/participant-details.browser.test.mjs`「participant details use actual index, styles and row controller without starting terminals」も通す（製品の行の制御。端末は起動しない）。
- **R-8** — `tests/account-panel.browser.test.mjs`「account-panel R-8: …」。
- **R-9** — `tests/account-panel.browser.test.mjs`「account-panel R-9: …」。
- **R-10** — `tests/account-panel.browser.test.mjs`「account-panel R-10: …」。
- **R-11** — `tests/account-panel.browser.test.mjs`「account-panel R-11: …」。
- **R-12** — `tests/account-panel.browser.test.mjs`「account-panel R-12: …」。
- **R-13** — `tests/account-panel.browser.test.mjs`「account-panel R-13: …」。
- **R-14** — `tests/account-panel.browser.test.mjs`「account-panel R-14: …」。
- **R-15** — `tests/participant-details.browser.test.mjs`（同上。トピックの切り替えで古いバッジが消えること）。
- **R-16** — `tests/account-panel.browser.test.mjs`「account-panel R-16: …」。

## 実現

- [src/screen/participants.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/participants.ts) — リストの突き合わせ（`members`）、種別（`GROUPS`）、行、操作、メニュー
- [src/styles/participants.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/participants.css) — 行・丸印・札・操作の列
