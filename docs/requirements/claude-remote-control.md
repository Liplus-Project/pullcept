# Claude Code の席へスマホから接続する

## 目的

Claude Code の席を、Claude Code 自身の Remote Control でスマホから続けられるようにする。アカウントの窓のスイッチ一つで切り替えられ、スイッチは起動オプションの文字列をそのまま映すので、保存する項目を別に増やさない。

## 要求

- **R-1 スイッチ** — 種別 `Claude Code` のアカウントの窓の「起動」に「スマホから接続（Remote Control）」のスイッチを置く。他の種別では出さない。
- **R-2 起動オプションを映す** — スイッチは起動オプションの欄に `--rc`・`--remote-control`・`--remote-control=<名前>` のどれかが一語として在るかを表示する。窓を開いたときも、欄に打ち込んだときも、その文字列から決める。手で `--rc` を書いたアカウントは開いた時点でオンであり、移し替えは要らない。
- **R-3 スイッチで欄を書き換える** — オンにすると、欄にどの綴りも無ければ末尾に `--remote-control` を足す（既に在れば欄を変えない）。オフにすると、三つの綴りを全部取り除き、残った空白を詰める。`--remote-control <名前>` のように空白を挟んで書いた名前の語はプロンプトと見分けられないので残す。
- **R-4 保存と効き目** — 保存されるのは起動オプションの文字列だけである。次の起動から効き、走っている席は変えない。Claude デスクトップと同時に使えるので、取り合いの注意は出さない。

## 適用範囲

- 種別 `Claude Code` のアカウント。接続そのもの（ペアリング・中継）は Claude Code が持ち、アプリは起動の行に旗を載せるだけである。
- スイッチの並びと見た目は [アカウントの窓の見た目](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-dialog-view.md) R-2 が持つ。Codex の席のスマホ接続は [Codex の席へスマホから接続する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-remote-control.md) が持つ。

## 合格条件

- **R-1** — 種別を `Codex CLI` に替えるとスイッチが隠れる。
- **R-2** — 起動オプションに `--rc` があるアカウントを開くとオンである。`--rcx` はオンにならず、`--remote-control=desk` はオンになる。
- **R-3** — `--verbose --rc` でオフにすると `--verbose` になり、オンにすると `--verbose --remote-control` になる。`--remote-control=desk -p` でオフにすると `-p` になる。
- **R-4** — オンで保存したアカウントの起動オプションの末尾が `--remote-control` である。

## 確認方法

- **R-1**〜**R-4** — `sidecar/test/frontend-lifecycle.test.mjs`「Claude Code remote switch mirrors --rc / --remote-control in the options and edits them (#432)」。

## 実現

- [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) — 綴りの判定（`hasRemoteControl`）と欄の書き換え
- [index.html](https://github.com/Liplus-Project/pullcept/blob/main/index.html) — スイッチの欄
