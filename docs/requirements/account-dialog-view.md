# アカウントの窓の見た目

## 目的

アカウントの窓を、項目が多くても読みやすく、保存と閉じるがいつでも押せる形にする。オン／オフの設定を、名前と説明と一緒に一目で読めるようにする。

## 要求

- **R-1 寸法** — アカウントの窓の幅の上限は `70rem`、高さの上限は `58rem` とし、それぞれ画面の寸法から `3rem` を引いた範囲に収める。本文だけをスクロールさせ、下の削除・保存・閉じるのボタンは表示し続ける。狭い画面では項目のメニューを上の横並びにする。
- **R-2 オン／オフの並び** — app-server 方式・スマホから接続（Codex、Claude Code の Remote Control）・利用上限の解除後の再開の三つは、項目名とその下の説明を左、スライド式のオン／オフを右に並べる。項目の中の名前と説明は近く、項目どうしは上下の余白と細い区切り線で分ける。狭い窓でもこの並びを保ち、項目名と説明は折り返す。
- **R-3 スイッチの作り** — スイッチはネイティブの checkbox に switch の役割と、項目名・説明との関連付けを持たせる。項目名のクリック・Space キー・フォーカスの表示・無効の状態・種別に応じた非表示を保ち、明暗の両方のテーマで状態を区別できる。
- **R-4 保存は「決定」で** — スイッチを変えても、保存は窓の保存の操作で行う。設定の値と、保存・起動・再開の動作はスイッチの見た目で変わらない。

## 適用範囲

- アカウントの窓の寸法とオン／オフの並び。窓の項目の中身（各設定が何をするか）はこのページの外である。項目を切り替えたときの動きは [動き](motion.md) R-6、ダイアログの語のボタンの形は [画面の色とボタンの形](screen-theme.md) R-8 が持つ。

## 合格条件

- **R-1** — 小さな画面でも窓が画面からはみ出さず、本文をスクロールしても保存と閉じるが見えている。
- **R-2** — 狭い窓でスイッチが項目名の右に残り、説明が折り返す。
- **R-3** — 項目名を押すとスイッチが切り替わり、Space でも切り替わる。
- **R-4** — スイッチを切り替えて閉じずに保存すると値が残り、保存せずに閉じると残らない。

## 確認方法

- **R-1**〜**R-3** — 未。
- **R-4** — `sidecar/test/frontend-lifecycle.test.mjs`「legacy accounts default remote off; opting in requires app-server and round-trips on save」「resume prompt switch: legacy accounts are on, off round-trips, shown only for Claude Code and Codex CLI」「Claude Code remote switch mirrors --rc / --remote-control in the options and edits them (#432)」、`tests/account-dialog.browser.test.mjs`「account save stays open, retries preserve identity and Codex options」。

## 実現

- [src/account-dialog.ts](../../src/account-dialog.ts) — 窓、スイッチ、保存
- [src/styles/account-dialog.css](../../src/styles/account-dialog.css) — 寸法とスイッチの並び
