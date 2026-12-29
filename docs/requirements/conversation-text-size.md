# 会話面の文字サイズ

## 目的

会話の言葉——部屋に並ぶ本文と、それを書く入力欄の本文——の大きさを、読む側が画面の他の部分を巻き込まずに変えられるようにする。

## 要求

- **R-1 効く範囲** — 会話面（`#room`）の行と、入力欄の本文（`#input`）が従う。会話面の側では、発言者名と時刻の見出しと丸印も本文と一緒に動き、行の最大幅（`46em`）と中央の列の幅（`--room-column`）も文字の大きさに連れる。入力欄の箱の最小の高さも文字の大きさに連れ、書ける行数は減らない。入力欄の操作列と宛先の候補、アカウントの一覧、診断面、端末は従わない（アカウントの一覧の丸印だけは従う、[アカウントの一覧](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-panel.md) R-5）。
- **R-2 範囲は置き場所で決める** — 寸法は `#room` と `#input` に直接載るカスタムプロパティ（`--room-font-size`）として持ち、共通の祖先や `:root` に載せて個別に打ち消す形を取らない。アカウントの一覧（`#participants`）と入力欄の箱（`#composer-box`）にも同じプロパティを載せるが、前者で読むのは丸印だけ、後者で読むのは列の幅だけである。
- **R-3 UI の大きさを割り戻す** — 会話面の文字は UI の大きさ（[設定メニューと表示の寸法](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/display-settings.md) R-3）に連れない。
- **R-4 段** — `0.7`・`0.75`・`0.8`・`0.85`・`0.9`・`1`・`1.1`・`1.25`・`1.4`・`1.6` rem の段から選び、両端が下限と上限である。既定は `1rem`（ブラウザ既定の `16px`）である。表示は既定に対する百分率である。
- **R-5 保持** — `localStorage` の `pullcept.room-font-size` に持ち、再起動しても保たれる。段に無い値が保存されていれば既定に戻す。画面の設定であり、参加者の属性ではない。誰の発言も同じ寸法で出す。
- **R-6 操作** — `Ctrl` + `=` / `-` / `0`（拡大 / 縮小 / 既定へ戻す）と、設定メニューの「表示」のピッカーで変える。キー操作は webview 自身のズームを止める。変えた値はピッカーにも出る。

## 適用範囲

- 会話の言葉の大きさ。UI 全体の大きさは [設定メニューと表示の寸法](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/display-settings.md)、端末の文字サイズは [診断面](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/terminal-pane.md) R-9 が持つ。

## 合格条件

- **R-1** — 文字サイズを上げると、会話の本文・見出し・丸印と入力欄の本文が大きくなり、操作列・アカウントの一覧の文字・端末は変わらない。
- **R-4** — `Ctrl` + `-` を繰り返しても `0.7rem` より小さくならない。
- **R-5** — 再起動の後も選んだ大きさが残る。段に無い値を保存しておくと既定で開く。
- **R-6** — `Ctrl` + `=` で webview 全体はズームしない。

## 確認方法

- **R-1** — `tests/display-terminal.browser.test.mjs`「conversation-text-size R-1: …」。
- **R-2** — `tests/display-terminal.browser.test.mjs`「conversation-text-size R-2: …」。
- **R-3** — `tests/display-terminal.browser.test.mjs`「conversation-text-size R-3: …」。
- **R-4** — `tests/display-terminal.browser.test.mjs`「conversation-text-size R-4: …」。
- **R-5** — `sidecar/test/frontend-lifecycle.test.mjs`「display initialization restores fonts before wiring changes without writing defaults」（保存値を戻すこと）。段に無い値の扱いは `tests/display-terminal.browser.test.mjs`「conversation-text-size R-5: …」。
- **R-6** — `tests/display-terminal.browser.test.mjs`「conversation-text-size R-6: …」。

## 実現

- [src/display-settings.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/display-settings.ts) — 段、保持、キー操作、ピッカー
- [src/styles/room.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/room.css)・[src/styles/composer.css](https://github.com/Liplus-Project/pullcept/blob/main/src/styles/composer.css) — `--room-font-size` の置き場所
