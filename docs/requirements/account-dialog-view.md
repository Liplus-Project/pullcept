# アカウントの窓の見た目

## 目的

アカウントの窓を、項目が多くても読みやすく、保存と閉じるがいつでも押せる形にする。オン／オフの設定を、名前と説明と一緒に一目で読めるようにする。

## 要求

- **R-1 寸法** — アカウントの作成・編集・削除は画面の中のダイアログで行い、OS の別の窓にしない。アカウントの窓の幅の上限は `70rem`、高さの上限は `58rem` とし、それぞれ画面の寸法から `3rem` を引いた範囲に収める。本文だけをスクロールさせ、下の削除・保存・閉じるのボタンは表示し続ける。狭い画面では項目のメニューを上の横並びにする。
- **R-2 オン／オフの並び** — app-server 方式・スマホから接続（Codex、Claude Code の Remote Control）・計画ツール（Codex、Claude Code）・利用上限の解除後の再開・ハートビート（#683）は、項目名とその下の説明を左、スライド式のオン／オフを右に並べる。項目の中の名前と説明は近く、項目どうしは上下の余白と細い区切り線で分ける。狭い窓でもこの並びを保ち、項目名と説明は折り返す。
- **R-3 スイッチの作り** — スイッチはネイティブの checkbox に switch の役割と、項目名・説明との関連付けを持たせる。項目名のクリック・Space キー・フォーカスの表示・無効の状態・種別に応じた非表示を保ち、明暗の両方のテーマで状態を区別できる。
- **R-4 保存は窓の「保存」で** — スイッチを変えても、保存は窓の保存の操作で行う。設定の値と、保存・起動・再開の動作はスイッチの見た目で変わらない。
- **R-5 項目に分ける** — 窓の欄は、左の項目の一覧と右のその項目の欄に分ける。項目は「基本」（名前・種別・色・画像）、「キャラクター」（キャラクター名・本文の欄）、「起動」（作業ディレクトリ・CLI コマンド・種別ごとの起動の設定・起動オプション・`CLI（汎用）` の再開コマンド・走る行・起動の行に載らない値の知らせ）、「ハートビート」（オン／オフ・間隔・開始時刻・指示文、[ハートビート](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/heartbeat.md) R-1）、「環境変数」、「サーバ」（種別 `mcp` のサーバの設定）である。どの項目を持つかは種別が決め、`admin` は「基本」だけ、`Claude Code` と `Codex CLI` は「基本」「キャラクター」「起動」「ハートビート」「環境変数」、`CLI（汎用）` は「基本」「キャラクター」「起動」「環境変数」、`mcp` は「基本」と「サーバ」を持つ。窓は開くたびに「基本」で開き、種別を変えて今の項目が無くなれば「基本」へ戻る。狭い窓（幅 `34rem` 以下）では項目の一覧が上のタブの列になり、欄の名前も箱の上へ移る。
- **R-6 項目は一つのフォーム** — 項目を切り替えても書きかけの欄は消えず、保存は見えていない項目の欄も含めて全部を読む。保存を止める理由と、削除・保存・閉じるは、どの項目の下にも出る。止める理由が見えていない項目の欄についてのものなら、その項目へ切り替える。理由が名前・種別・起動オプション・環境変数の値の誤りなら、その欄に焦点を置く。キャラクターの本文（確認の押し直し・ファイルの場所の変化・読み書きの失敗）、画像（書き込みと削除の失敗）、サーバの設定（設定ファイルへの書き込みの失敗）が理由なら、項目を切り替えるだけで焦点は移さない。本文とサーバの設定は、アプリが欄の値を断ったときも同じである。
- **R-7 「環境変数」の項目** — 窓の幅に関わらず、見出しを上、欄を下に置く。欄は項目の幅いっぱいと残りの高さを使い、10 行より低くならない。字は等幅で、長い行は折り返さずに欄の中で横へスクロールする。欄の下に「1 行に 1 つ、名前=値 の形で書きます。」と添える。
- **R-8 下のボタンの並び** — 下のボタンは左に「削除」、右に「保存」「閉じる」の順で並び、Tab の順も同じである。「削除」は新しく作る窓には出ない。「保存」と「閉じる」は通常時の背景を透明にし、文字・枠・キーボードフォーカスの表示を保つ。

## 適用範囲

- アカウントの窓の寸法・項目の分け方・オン／オフの並び。窓の項目の中身（各設定が何をするか）はこのページの外である。項目を切り替えたときの動きは [動き](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/motion.md) R-6、ダイアログの語のボタンの形は [画面の色とボタンの形](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/screen-theme.md) R-8 が持つ。

## 合格条件

- **R-1** — 小さな画面でも窓が画面からはみ出さず、本文をスクロールしても保存と閉じるが見えている。
- **R-2** — 狭い窓でスイッチが項目名の右に残り、説明が折り返す。
- **R-3** — 項目名を押すとスイッチが切り替わり、Space でも切り替わる。
- **R-4** — スイッチを切り替えて閉じずに保存すると値が残り、保存せずに閉じると残らない。
- **R-5** — 種別 `admin` の窓には「基本」しか無く、`mcp` の窓には「サーバ」が在り「起動」が無い。「ハートビート」の項目は `Claude Code` と `Codex CLI` の窓に在り、`CLI（汎用）` の窓には無い。
- **R-6** — 「起動」の項目で起動オプションに `--settings` を書き、「キャラクター」の項目で名前を書いて「基本」から保存すると、「起動」の項目へ切り替わって起動オプションの欄に焦点が来る。ほかのアカウントも使うキャラクターの本文を書き換えて「基本」から「保存」を押すと、「キャラクター」の項目へ切り替わり、焦点は「保存」に残る。
- **R-8** — 下のボタンが左から「削除」「保存」「閉じる」の順に並ぶ。

## 確認方法

- **R-1** — `tests/account-dialog-view.browser.test.mjs`「account-dialog-view R-1: …」。
- **R-2** — `tests/account-dialog-view.browser.test.mjs`「account-dialog-view R-2: …」。
- **R-3** — `tests/account-dialog-view.browser.test.mjs`「account-dialog-view R-3: …」。
- **R-4** — `sidecar/test/frontend-lifecycle.test.mjs`「legacy accounts default remote off; opting in requires app-server and round-trips on save」「resume prompt switch: legacy accounts are on, off round-trips, shown only for Claude Code and Codex CLI」「Claude Code remote switch mirrors --rc / --remote-control in the options and edits them (#432)」、`tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」。
- **R-5** — `tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」（項目の切り替え）。種別ごとの項目と、開くたびに「基本」から始まることは `tests/account-dialog-view.browser.test.mjs`「account-dialog-view R-5: …」。
- **R-6** — `tests/account-dialog-view.browser.test.mjs`「account-dialog-view R-6: the sections are one form: …」（書きかけが消えないこと、保存が見えていない項目も読むこと、止める理由とボタンがどの項目にも出ること、拒否した欄の項目へ切り替わること）。その欄に焦点が残ることは `tests/account-dialog-view.browser.test.mjs`「account-dialog-view R-6: a refusal about a field out of view leaves the focus on that field: …」。本文・画像・サーバの設定が理由のときに焦点を移さないことは `tests/account-dialog-view.browser.test.mjs`「account-dialog-view R-6: a refusal over the character's body, the image or the server brings its section and leaves the focus on 保存: …」。
- **R-7** — `tests/account-dialog-view.browser.test.mjs`「account-dialog-view R-7: …」。
- **R-8** — `tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」（DOM の順と画面の上の位置）。

## 実現

- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 窓、スイッチ、保存
- [src/styles/account-dialog.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/account-dialog.css) — 寸法とスイッチの並び
