# 画面の色とボタンの形

## 目的

画面のどの面に載っていても、操作が同じ形に読め、ライトとダークの両方で読めるようにする。画面が前に出す操作を一つに絞る。

## 要求

- **R-1 二つの地色** — 面の地色は二つである。`--bg` が窓の地、`--surface` が面そのもの（トピックの一覧・設定の項目の列）の色味である。添付の札・ダイアログのログと注記・宛先の候補の選択中の項目は `--tint` で塗る。右の面（アカウント）の地は専用の `--participants-ground` である。
- **R-2 ボタンは枠も塗りも持たない** — 画面に載るボタン（タイトルバー、トピックの一覧、アカウントの一覧と行の操作とそのメニュー、セッション ID のコピー、端末面のヘッダ）は線画のアイコンだけで描き、普段は枠も塗りも無い。カーソルを乗せたときだけ `--hover` の塗りが出る。
- **R-3 名前とキーはツールチップ** — 語を持たないボタンは、何をするかを `title` と `aria-label` で言う。キーを持つ操作は名前の後ろに括弧で添える（「トピックの開閉（Ctrl+B）」「送信（Enter）」）。キーを持たない操作には何も添えない。
- **R-4 線画** — タイトルバーの「設定」は歯車、添付は斜めのクリップ、送信は紙飛行機、最新の発言へは下向きの山形で描く。これらと、終了の四角・アーカイブ・元に戻すの線画は Tabler Icons（outline、MIT）を画面の 16 の格子へ写したもので、ライセンスの表記は `NOTICE.txt` に置く。メニューの「編集」の歯車は自前の線画であり、「設定」の歯車とは形が違う。
- **R-5 送信だけは塗る** — `送信` は塗ったボタンとして残す。地はライトとダークのどちらでも `--send-ground`（`#1e9be8`、アプリのアイコンの青）、線画は `--send-ink`（白）である。カーソルの下では地を黒へ 15% 寄せる。`--accent` は送信の色に使わない。
- **R-6 カーソルの塗りは影** — `--hover` は半透明の黒（ダークでは白）であり、どの地の上でも同じだけ持ち上がる。
- **R-7 選択は塗りで言う** — 選択中の端末タブ、アカウントの一覧の選択中の行、トピックの一覧の選択中の行（と索引に無いトピックに居る間の「新規」）、設定の開いている項目は `--selected` で塗る。`--selected` は `--hover` より一段濃い。端末タブは加えて文字色が `--muted` から参加者の色へ変わる。
- **R-8 枠を残すもの** — 入力欄・テキストエリア・選択肢は `--bg` の地と `--line` の枠を持つ。ダイアログの語のボタン（`取消` `停止` `終了` `削除` `閉じる` `保存` など）は枠を持ち、確認のダイアログで行為を担う側の答え（`停止`・`終了`・`削除`・`保存せずに閉じる`）は `--danger` で塗る。アカウントの窓の「保存」「閉じる」は地を透明にし、枠とフォーカスを保つ。状態の札（「待機」など）は操作ではなく表示であり、塗ってよい。
- **R-9 ライトの色** — ライトのテーマは次の値を持つ。ダークは別の値を持つ。

  | トークン・場所 | ライト |
  |---|---|
  | `--muted` | `#73726c` |
  | `--accent` | `#185fa5` |
  | `--line` | `#e2e2e1` |
  | `--surface` | `#fbfbf9` |
  | `--participants-ground` | `#fcfcfb` |
  | `--tint` | `#f4f4f7` |
  | `--selected` | `#edece8` |
  | `--hover` | 黒 4% |
  | `--composer-line`（入力欄の枠） | 黒 20% |
  | 「考え中…」「出力中」などの札 | 地 `--ok-ground` `#eaf3de`、文字 `--ok` `#3b6d11` |
  | それ以外の札（未起動など） | 地 `--badge-ground` `#f1efe8`、文字 `--muted` |
  | 頭文字の丸 | 地は参加者の色 13% を `--bg` に、文字は参加者の色 75% を黒に混ぜる |
  | 画面の人の吹き出し | 地は参加者の色 9% を `--bg` に、縁は 35% を `--bg` に混ぜた 1px の内側の線 |

  ダークでは札の地は語の色を 14% 混ぜたもの、頭文字の丸は地 22%・文字は参加者の色そのもの、吹き出しは地 14% で縁は見えない。`--hover` は白 8%、`--selected` は白 13% を地に重ねる。「起動失敗」の札は両方のテーマで `--danger` を薄く混ぜた地である。
- **R-10 色はトークンで書く** — 画面の色は直値ではなくトークンで書き、`:root` とダークの両方に値を持たせる。
- **R-11 右の面のカード** — 右の面のカード（状態・TODO・詳細）の枠は専用のテーマ変数（`--participants-card-line`、ライトで `#e3e3e2`）で描き、ダークでは区切り線と同じ色にする。

## 適用範囲

- 画面全体の色とボタンの形。参加者ごとの色は [参加者ごとの色](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/participant-colors.md)、会話面の吹き出しの形は [画面の人の行](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/own-posts.md) が持つ。
- 最新の発言へのボタンは会話の文字の上に重なるため、地と枠と影を持つ（[会話面のスクロール](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-scrolling.md)）。

## 合格条件

- **R-2** — タイトルバーのボタンは、カーソルを乗せるまで枠も地も無い。
- **R-3** — 送信のツールチップが「送信（Enter）」である。
- **R-5** — 送信はライトとダークで同じ青で、カーソルの下で少し濃くなる。
- **R-7** — 選択中の行にカーソルを乗せた行と見分けの付く塗りがある。
- **R-8** — セッションの終了の確認で `終了` が塗られ、`取消` は枠だけである。
- **R-9** — ライトで右の面の地が `#fcfcfb`、選択中の行が `#edece8` である。
- **R-10** — ダークに切り替えても、白の直値で描かれた部分が残らない。

## 確認方法

- **R-1** — `tests/theme-motion.browser.test.mjs`「screen-theme R-1: …」。
- **R-2** — `tests/theme-motion.browser.test.mjs`「screen-theme R-2: …」。
- **R-3** — `tests/theme-motion.browser.test.mjs`「screen-theme R-3: …」。
- **R-4** — `tests/theme-motion.browser.test.mjs`「screen-theme R-4: …」（`ICONS` の線画がボタンに描かれ、16 の格子で、`NOTICE.txt` に Tabler Icons の表記があること）。
- **R-5** — `tests/theme-motion.browser.test.mjs`「screen-theme R-5: …」。
- **R-6** — `tests/theme-motion.browser.test.mjs`「screen-theme R-6: …」。
- **R-7** — `tests/theme-motion.browser.test.mjs`「screen-theme R-7: the picked terminal tab, account row: …」。端末タブの文字色は `tests/theme-motion.browser.test.mjs`「screen-theme R-7: the picked terminal tab's words turn from --muted to the participant's colour: …」。
- **R-8** — `tests/theme-motion.browser.test.mjs`「screen-theme R-8: fields are --bg framed in --line: …」。アプリの終了の確認のボタンは `tests/theme-motion.browser.test.mjs`「screen-theme R-8: the quit question's 取消 is framed like the other dialogs' and its 終了 filled: …」。
- **R-9** — `tests/theme-motion.browser.test.mjs`「screen-theme R-9: …」。
- **R-10** — `tests/theme-motion.browser.test.mjs`「screen-theme R-10: every colour token has its value in light and in dark: …」。トークンの外に直値が無いことは `tests/theme-motion.browser.test.mjs`「screen-theme R-10: no colour is written as a literal outside the token blocks: …」。
- **R-11** — `tests/theme-motion.browser.test.mjs`「screen-theme R-11: …」。

## 実現

- [src/styles/base.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/base.css) — トークン（ライトとダーク）
- [src/screen/base.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/base.ts) — 線画（`ICONS`）
- [src/styles/composer.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/composer.css) — 送信の塗り
- [NOTICE.txt](https://github.com/Liplus-Project/pullcept/blob/main/NOTICE.txt) — Tabler Icons の表記
