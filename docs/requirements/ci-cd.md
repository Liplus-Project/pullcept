# CI と配布のビルド

## 目的

main へ入る変更を、アプリが動く Windows の上で型・ビルド・テストに通してから取り込めるようにし、リリースを公開したら同じ形のビルドでインストーラーを作ってそのリリースに付ける。

## 要求

- **R-1 Windows で確かめる** — main への push と main へ向けた pull request で、Windows の上で次を走らせる：依存を `npm ci` で入れること、画面の型検査とビルド、サイドカーの型検査とテスト、まとめたサイドカーと同梱する Node.js での部屋の往復と webhook のブリッジのテスト（`npm run sidecar:bundle` の後、[インストール版のサイドカー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/installed-sidecar.md)）、HTML プレビューの Edge での試験、`src-tauri` の Rust のコンパイル確認（`x86_64-pc-windows-gnu`）、tauri に依存しない各 crate のテスト、パッチした portable-pty の ConPTY の終了の試験、版を固定した Codex CLI でのモデルを呼ばない試験、大きいアイコンの確認。
- **R-2 webhook のブリッジを Node 24 でも確かめる** — 同じ契機で、Node 24 の上で webhook のブリッジのテスト（`sidecar/test/webhook-bridge.test.mjs`）を別のジョブとして走らせる。
- **R-3 一つの関門** — ブランチ保護が求める状態は `CI` の一つだけである。`CI` は R-1・R-2・R-6 のジョブの結果を待ち、どれかが成功でなければ失敗する。ジョブを足したら `CI` の待つ先に足し、ブランチ保護の設定は変えない。
- **R-4 Rust は stable に追随する** — CI と配布のビルドは、どちらも走った時点の stable の Rust を使い、版を固定しない。Rust のキャッシュの鍵は実際に入った版を含み、別の版で作ったものを戻さない。
- **R-5 リリースの公開でインストーラーを作る** — GitHub のリリースが公開されたら、Windows の上で依存を `npm ci` で入れ、キャッシュから戻った古いインストーラー（`src-tauri/target/release/bundle`）を消してから `npm run tauri:build` でアプリをビルドし（`--config src-tauri/tauri.bundle.conf.json`。同梱の Node.js とまとめたサイドカーを入れる）、`scripts/check-bundle.mjs` で中身を確かめ、検査に通ったときだけ、NSIS（`*-setup.exe`）と MSI をそのリリース（同じタグ）に付ける。
- **R-6 インストーラーを PR でも作る** — R-1 と同じ契機で、Windows の上で、キャッシュから戻った `src-tauri/target/release/bundle` を消してから `npm run tauri:build` を別のジョブ（`installer`）として走らせ、`scripts/check-bundle.mjs` で、MSI と NSIS が `pullcept.exe` の隣の `node.exe` と `sidecar/index.mjs` などを持つこと、MSI から展開した `node.exe` で `sidecar/index.mjs` が `initialize` に答え、`sidecar/webhook-bridge.mjs` が起動して終わることを確かめる。確かめた NSIS（`*-setup.exe`）と MSI は、リリース前の実機確認に配るものと同じ msvc ビルドを使えるよう、ワークフローの artifact（`pullcept-installers-<コミットの SHA>`）として 7 日間残す。

## 適用範囲

- このリポジトリの GitHub Actions（`.github/workflows/ci.yml`・`cd.yml`）。
- リリースを作ること、Latest にすることは人の判断であり、ここでは扱わない。インストーラーに同梱するものは [第三者のライセンス表記](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/third-party-notices.md) R-5 が持つ。

## 合格条件

- **R-1** — main へ向けた pull request で、R-1 の各段が走り、どれかが失敗すれば `CI` が失敗する。
- **R-3** — `check`・`bridge-node24`・`installer` のどれかが失敗・取消のとき、`CI` が失敗する。
- **R-5** — リリースを公開すると、そのリリースにインストーラーが付く。`scripts/check-bundle.mjs` に落ちたインストーラーは付かない。
- **R-6** — 同梱物が欠けたインストーラーでは `installer` が失敗する。成功した `installer` の run には、NSIS と MSI を一つずつ持つ artifact が残る。

## 確認方法

R-1〜R-5 のテストは `.github/workflows/ci.yml`・`cd.yml` の書き方を読んで照合する。ワークフローそのものを走らせて試すものではない。

- **R-1** — `sidecar/test/ci-cd.test.mjs`「ci-cd R-1: CI runs every check the requirement names on Windows, on push to main and on pull requests to main」。モデルを呼ばないことは、各試験の作りのうち API キーを外すことだけ見る。
- **R-2** — `sidecar/test/ci-cd.test.mjs`「ci-cd R-2: the webhook bridge test runs again as its own job on Node 24」。
- **R-3** — `sidecar/test/ci-cd.test.mjs`「ci-cd R-3: the CI gate waits on every other job and fails unless each succeeded」。ブランチ保護が求めるのが `CI` だけであることは未（リポジトリの外の GitHub の設定で、テストから読まない）。
- **R-4** — `sidecar/test/ci-cd.test.mjs`「ci-cd R-4: CI and the release build follow stable Rust, and the Rust caches are keyed by the installed version」。
- **R-5** — `sidecar/test/ci-cd.test.mjs`「ci-cd R-5: publishing a release builds, checks and only then attaches the installers to that release」。実際にリリースへ付くことは未（リリースを公開しないと走らない）。
- **R-6** — `scripts/check-bundle.mjs`（ジョブそのもの）。

## 実現

- [.github/workflows/ci.yml](https://github.com/Liplus-Project/pullcept/blob/main/.github/workflows/ci.yml) — `check`・`bridge-node24`・`installer`・関門の `CI`、Rust の版とキャッシュの鍵
- [scripts/check-bundle.mjs](https://github.com/Liplus-Project/pullcept/blob/main/scripts/check-bundle.mjs) — インストーラーの中身と起動の検査
- [.github/workflows/cd.yml](https://github.com/Liplus-Project/pullcept/blob/main/.github/workflows/cd.yml) — リリースの公開でのビルド、検査、添付
