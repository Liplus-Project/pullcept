# 第三者のライセンス表記

## 目的

アプリに入れて配る第三者のライブラリ・crate・Node.js について、版ごとの名前・ライセンス・著作権表示と本文をインストーラーに同梱し、縛りの強いライセンスのものを入れない。

## 要求

- **R-1 画面のライブラリの表記** — `THIRD-PARTY-NOTICES.txt` は、画面のコードが読み込むパッケージ（`scripts/third-party-notices.mjs` の `ROOTS`：端末、Tauri の API、入力欄のエディターと色分け、スマホ接続の QR、発言の Markdown と図、HTML のプレビュー）を起点に、`package-lock.json` の依存（peer を含む）をたどった全パッケージを、ロックファイルの版で挙げる。各パッケージについて、名前・版・ライセンスと、`node_modules` のそのパッケージが持つライセンスのファイルの本文を写す。ブラウザの束に入らない依存（`qrcode` の `pngjs`・`yargs`、`fastdom` の `strictdom`）はたどらない。
- **R-2 画面のライブラリのライセンス** — 許すのは MIT・BSD-3-Clause・BSD-2-Clause・ISC・Apache-2.0・0BSD・Unlicense だけである。`A OR B` の選択は、許すものが一つでもあればそれで受ける（`dompurify` は Apache-2.0 で受ける）。`AND` は受けない。ライセンスの示し方が他と違うものは名前を挙げて受ける：`package.json` に記載の無い `khroma`、README の節にだけ持つ `fastdom`、`LICENSE.spdx` しか持たない `@tauri-apps/plugin-clipboard-manager`（記録の著作権表示と、同じ二つのライセンスを持つ `@tauri-apps/api` の本文を載せる）。選択の一つずつに分かれたライセンスのファイルは全部を載せる。許す外のもの、ライセンスのファイルが無いもの（名前を挙げた例外を除く）、`node_modules` の版がロックファイルと違うものがあれば、ファイルを作らずに止まる。EPL-2.0 の `elkjs` は入れない。
- **R-3 Rust の crate の表記** — `THIRD-PARTY-NOTICES-RUST.txt` は、Windows 版（`x86_64-pc-windows-msvc`）の通常の依存でたどれる第三者の crate を、`src-tauri/Cargo.lock` の版で挙げ、各 crate が持つライセンスのファイルの本文を写す。ライセンスのファイルを持たない crate は、名前を挙げたものだけ `scripts/rust-licences/` の本文を写す。
- **R-4 Rust の crate のライセンス** — `AND` の各項に許すライセンスの選択が一つあることを求める。MPL-2.0 は名前を挙げた 5 件（`cssparser`・`cssparser-macros`・`dtoa-short`・`option-ext`・`selectors`）だけを、書き換えずに使うものとして受ける。許す外のものやライセンスのファイルの無いものがあれば止まる。
- **R-5 インストーラーに入れる** — `LICENSE`・`NOTICE.txt`・`THIRD-PARTY-NOTICES.txt`・`THIRD-PARTY-NOTICES-RUST.txt` をインストーラーに同梱する（`src-tauri/tauri.conf.json` の `bundle.resources`）。
- **R-7 サイドカーと Node.js の表記** — `THIRD-PARTY-NOTICES.txt` は、インストーラーに入るまとめたサイドカーの束（[インストール版のサイドカー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/installed-sidecar.md) R-2）に esbuild が入れたパッケージを、その metafile から読んで、依存をたどらずにそのまま挙げる。許すライセンスは R-2 と同じである。公開したファイルにライセンスを持たない `github-webhook-mcp` は、名前を挙げて、そのリポジトリの NOTICE と LICENSE（`scripts/npm-licences/`）を写す。同梱する Node.js は、固定した版の LICENSE（`scripts/node-licence/LICENSE`）を写す。
- **R-6 版を上げたら作り直す** — 画面のライブラリかサイドカーのパッケージを足すか版を上げたら、または同梱する Node.js の版を上げたら（`scripts/node-licence/LICENSE` も差し替える）`node scripts/third-party-notices.mjs` で、Rust の crate を足すか版を上げたら `node scripts/rust-notices.mjs` でファイルを作り直す。

## 適用範囲

- アプリに入れて配るものだけ。開発のときだけ使う道具は対象外である。Pullcept 自身の crate（パスの crate）は挙げない。

## 合格条件

- **R-1** — ロックファイルから作った内容と `THIRD-PARTY-NOTICES.txt` が一致し、入力欄と発言の描画が読み込むパッケージがすべて起点と依存にある。
- **R-2** — `elkjs` が一覧に無い。
- **R-3** — `THIRD-PARTY-NOTICES-RUST.txt` が挙げる crate と版がすべて `src-tauri/Cargo.lock` にある。
- **R-5** — インストーラーの同梱物に四つのファイルがある。
- **R-7** — 束に入ったパッケージがすべて一覧にあり、Node.js が固定した版で載る。

## 確認方法

- **R-1** — `sidecar/test/third-party-notices.test.mjs`「THIRD-PARTY-NOTICES.txt is what the script writes from the lock (run it after a bump)」、「every package src/composer.ts imports is a root of the notices and a dependency of the app」、「local QR's browser renderer and browser dependency carry notices」、「the post renderer's libraries are roots of the notices and dependencies of the app (#431)」。
- **R-2** — `sidecar/test/third-party-notices.test.mjs`「the post renderer's libraries are roots of the notices and dependencies of the app (#431)」（`elkjs` が無いこと）。許すライセンスの判定そのものは、ファイルを作るときに止まることで確かめる。
- **R-3** — `sidecar/test/third-party-notices.test.mjs`「THIRD-PARTY-NOTICES-RUST.txt lists only crates at the versions Cargo.lock holds, and ships (#360)」。
- **R-4** — `sidecar/test/third-party-notices.test.mjs`「the Rust notices take only allowed licences and stop on a crate with none (third-party-notices R-4)」（作った `cargo metadata` を渡し、`AND` の各項・`/` の選択・MPL-2.0 の 5 件・ライセンスのファイルの無い crate で止まることを見る）、「THIRD-PARTY-NOTICES-RUST.txt is what the script writes from cargo metadata (run it after a crate bump)」（実際の依存がすべて判定を通ること）。
- **R-5** — `sidecar/test/third-party-notices.test.mjs`「the installer carries the notices」、「THIRD-PARTY-NOTICES-RUST.txt lists only crates at the versions Cargo.lock holds, and ships (#360)」。「the installer carries Pullcept's own LICENSE beside the notices (third-party-notices R-5)」。できたインストーラーが四つのファイルを持つことは、CI の `installer` ジョブの `scripts/check-bundle.mjs` が NSIS と、英語・日本語の MSI のすべてで確かめる。
- **R-7** — `sidecar/test/third-party-notices.test.mjs`「the sidecar bundle's packages and the shipped Node.js carry notices, and the installer carries both (#699)」。
- **R-6** — 画面の側は R-1 の最初のテストが、作り直していない `THIRD-PARTY-NOTICES.txt` で落ちる。Rust の側は、`src-tauri/Cargo.lock` に無い版が残っていれば R-3 のテストが、足した crate が載っていなければ「THIRD-PARTY-NOTICES-RUST.txt is what the script writes from cargo metadata (run it after a crate bump)」が落ちる（cargo と crate のソースが要る。CI の `check` ジョブには両方ある）。

## 実現

- [scripts/third-party-notices.mjs](https://github.com/Liplus-Project/pullcept/blob/main/scripts/third-party-notices.mjs) — 画面のライブラリの表記（`ROOTS`・許すライセンス）、サイドカーの束のパッケージ（`sidecarPackages`）と Node.js
- [scripts/rust-notices.mjs](https://github.com/Liplus-Project/pullcept/blob/main/scripts/rust-notices.mjs) — Rust の crate の表記（MPL-2.0 の 5 件、`scripts/rust-licences/`）
- [src-tauri/tauri.conf.json](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/tauri.conf.json) — 同梱物（`bundle.resources`）
