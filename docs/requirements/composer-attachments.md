# 入力欄の添付

## 目的

ファイルや画像を、本文と一緒に出ていくものとして入力欄に載せ、送る前に何が付いているかを見て外せるようにする。

## 要求

- **R-1 入口は三つ** — (1) 操作列の左の組の先頭の添付のボタン（斜めのクリップ、「添付」）がシステムのファイルの窓を開き、選んだファイルを札にする（一度に何個でも選べる）。(2) 入力欄へファイルを落とすと札になる。(3) 本文に焦点がある間の `Ctrl+V` は、クリップボードがファイルや画像を持ち、文字を持たないときだけ札にする。文字を持つときは文字を貼る。
- **R-2 落とす先は入力欄だけ** — ドロップは Tauri が受けてパスと落ちた位置を知らせ、画面は位置が入力欄（`#composer`）の上かどうかで決める。他の場所に落としたものは何もしない。ドロップは webview の購読（`getCurrentWebview().onDragDropEvent`）で受ける。ファイルを入力欄の上に持っている間は、箱の枠が `--accent` になり地がうっすら色づく。
- **R-3 札** — 添付したファイルは、箱の中の本文の欄の上に、ファイルの名前の札として一つずつ並ぶ。札は `--tint` で塗り、右端の `✕`（「外す」）で外せる。`✕` は枠も塗りも無い線画で、カーソルの下でだけ `--hover` が出る。長い名前は札の幅（`18rem`）で末尾を省略し、`✕` は押し出されない。全文はツールチップに出る。札も `✕` も UI 全体の軸に従い、会話面の文字サイズに従わない。
- **R-4 画像の札** — ボタンで選んだ画像と貼り付けた画像（png / jpg / jpeg / gif / webp）は、`3.5rem` 四方に切り抜いた絵の札になり、`✕` は絵の右上の角に丸い地で載る。名前はツールチップと読み上げに残る。絵を押すと会話の絵と同じ大きな表示が開く（[会話の中の添付](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/post-attachments-view.md) R-5）。`✕` は外すだけである。ドロップした画像は送るまで名前の札のままである。
- **R-5 焦点を奪わない** — 添付のボタンと `✕` は押下で焦点を奪わない。ファイルの窓を閉じた後とドロップの後は本文に焦点を戻す。
- **R-6 送ると札は消える** — 送ると札は消え、本文の後ろに保存先のパスの段が付く（[添付](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-attachments.md) R-1）。床に拒まれたときと送れなかったときは、本文と一緒に札も戻る。

## 適用範囲

- 入力欄の添付の入口と札。保存先・名前・送り方は [添付](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-attachments.md) が持つ。

## 合格条件

- **R-1** — Excel のセルをコピーして貼ると、画像の札ではなく文字が入る。画像だけをコピーして貼ると札になる。
- **R-2** — 会話面に落としたファイルは札にならず、入力欄に落としたファイルは札になる。
- **R-3** — 長い名前の札でも `✕` が見えて押せる。
- **R-4** — 貼り付けた画像が絵の札になり、押すと大きく出る。
- **R-5** — 添付のボタンでファイルを選んだ後、そのまま本文を打てる。
- **R-6** — 床に拒まれた発言は、札も一緒に入力欄へ戻る。

## 確認方法

- **R-1** — `tests/composer-box.browser.test.mjs`「composer-attachments R-1: …」（ファイルの窓は `plugin:dialog|open` の呼び出しまで。OS の窓そのものは未）。
- **R-2** — `sidecar/test/composer-drop.test.mjs`「the composer's file drop is heard on the webview while tauri is unstable」。
- **R-3** — `tests/composer-box.browser.test.mjs`「composer-attachments R-3: …」。
- **R-4** — `tests/composer-box.browser.test.mjs`「composer-attachments R-4: …」。
- **R-5** — `tests/composer-box.browser.test.mjs`「composer-attachments R-5: …」。
- **R-6** — `tests/composer-box.browser.test.mjs`「composer-attachments R-6: …」。

## 実現

- [src/screen/composer.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/screen/composer.ts) — 札、入口、ドロップ、戻し
- [src/styles/composer.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/composer.css) — 札と画像の札の寸法
