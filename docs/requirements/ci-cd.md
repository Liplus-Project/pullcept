# CI と配布のビルド

## 目的

main へ入る変更を、アプリが動く Windows の上で型・ビルド・テストに通してから取り込めるようにする。リリースには、受入テストで実機確認したファイルそのもの（候補コミットの main の CI が作って検査したインストーラー）を付け、ビルドし直したものは付けない。

## 要求

- **R-1 Windows で確かめる** — main への push と main へ向けた pull request で、Windows の上で次を走らせる：依存を `npm ci` で入れること、画面の型検査とビルド、サイドカーの型検査とテスト、まとめたサイドカーと同梱する Node.js での部屋の往復と webhook のブリッジのテスト（`npm run sidecar:bundle` の後、[インストール版のサイドカー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/installed-sidecar.md)）、HTML プレビューの Edge での試験、`src-tauri` の Rust のコンパイル確認（`x86_64-pc-windows-gnu`）、tauri に依存しない各 crate のテスト、パッチした portable-pty の ConPTY の終了の試験、版を固定した Codex CLI でのモデルを呼ばない試験、大きいアイコンの確認。
- **R-2 webhook のブリッジを Node 24 でも確かめる** — 同じ契機で、Node 24 の上で webhook のブリッジのテスト（`sidecar/test/webhook-bridge.test.mjs`）を別のジョブとして走らせる。
- **R-3 一つの関門** — ブランチ保護が求める状態は `CI` の一つだけである。`CI` は R-1・R-2・R-6 のジョブの結果を待ち、どれかが成功でなければ失敗する。ジョブを足したら `CI` の待つ先に足し、ブランチ保護の設定は変えない。
- **R-4 Rust は stable に追随する** — CI のビルドは、走った時点の stable の Rust を使い、版を固定しない（配布するインストーラーも CI が作る。R-5）。Rust のキャッシュの鍵は実際に入った版を含み、別の版で作ったものを戻さない。
- **R-5 受入で確かめたインストーラーでリリースを作る** — リリースはビルドしない。リリースの作成は、手で始めるワークフロー（`cd.yml`、workflow_dispatch）一つが行う。入力は版のタグ（`vMAJOR.MINOR.PATCH`）、受入の結果のコメント（R-8 の形、URL か id）、リリースの概要である。候補コミットと SHA-256 は入力に取らず、結果のコメントから読む。ワークフローは、そのコメントがこのリポジトリの `acceptance` ラベルの issue の上にあり、リポジトリの member（OWNER・MEMBER・COLLABORATOR）が書いたもので、判定が `passed` であり、そのコミットが issue の本文が今の候補として名指すコミットと同じであることを確かめる。次に、タグがまだ無いこと（git のタグも、下書きを含むリリースも）を確かめ、そのコミットで main への push で走って成功した CI の run から `pullcept-installers-<コミットの SHA>` を取り出し、NSIS（`*-setup.exe`）が一つと、R-9 の言語ごとの MSI（`*_en-US.msi`・`*_ja-JP.msi`）が一つずつあり、ほかに何も無いこと、ファイル名が記録の名前と同じでタグの版を持つこと、各ファイルの SHA-256 が記録と一致することを確かめる。下書きを作る直前に、そのコミットの `.github/workflows/` のどのファイルも、既定ブランチに同じ中身であることを確かめる。既定ブランチと比べてワークフローのファイルを足すか変えているコミットには、GitHub が `GITHUB_TOKEN` でのリリースの作成を許さない（[Create a release](https://docs.github.com/en/rest/releases/releases#create-a-release)）。既定ブランチにだけあるファイルでは止めない。違うファイルがあるときは、そのファイルの名前と、直し方（候補を main の新しいコミットに取り直し、実機確認をやり直す）を理由に出す。そのあとで、記録のコミットを対象に下書きのリリースを作り（本文は概要と自動生成のノート）、三つを付け、最後に公開して Latest にする。タグは公開のときに記録のコミットに作られる。コメントが無い、`acceptance` の issue に無い、今の候補と違うコミットの記録である、run が無い、artifact が無いか期限切れ、ファイルが足りないか余る、名前・版・SHA-256 が合わない、ワークフローのファイルが既定ブランチと違う、のどれでも、理由を出して失敗し、何も公開しない。ビルドし直す道は無い。途中で作った下書きは消す。リリースの作成と Latest にすることは人の go の後に AI がこのワークフローを始めて行う。
- **R-6 インストーラーを PR でも作る** — R-1 と同じ契機で、Windows の上で、キャッシュから戻った `src-tauri/target/release/bundle` を消してから `npm run tauri:build` を別のジョブ（`installer`）として走らせ、`scripts/check-bundle.mjs` で、NSIS が一つと R-9 の言語ごとの MSI が一つずつあること、そのすべてが `pullcept.exe` の隣の `node.exe` と `sidecar/index.mjs` などを持つこと、どの MSI でも、そこから展開した `node.exe` で `sidecar/index.mjs` が `initialize` に答え、`sidecar/webhook-bridge.mjs` が起動して終わることを確かめる。検査の後の一時フォルダーの削除は、ファイルが使用中なら上限のある回数だけやり直し、それでも消せなければジョブを落とす（#816）。確かめた NSIS（`*-setup.exe`）と二つの MSI は、ワークフローの artifact（`pullcept-installers-<コミットの SHA>`）として残す。main への push の run は 30 日（受入テストが修正待ちや週末をまたいでもリリースまでに切れない長さ）、pull request の run は 7 日である。
- **R-7 Cargo.lock を依存の今の形に保つ** — R-1 と同じ契機で、git が追う `Cargo.lock` のすべてについて、`--locked` を付けた cargo が書き換えなしに依存を解けることを、ほかの cargo の段より前に確かめる。対象は手で並べず、CI で試験しない crate の lock も含む。合わないものがあれば、そのファイルをすべて名指しして失敗する。
- **R-8 受入テストは CI のインストーラーで行う** — リリース前の実機確認は、候補コミットの main への push の CI が残した `pullcept-installers-<コミットの SHA>` のファイルで行う。`acceptance` issue の本文は、今の候補を一行 `candidate: <40 桁のコミットの SHA>` で持つ（この形の行は本文に一つだけ）。候補を替えるときはこの行を書き換え、前の候補の結果のコメントはスレッドに履歴として残す（R-5 は今の候補と違うコミットの記録では公開しない）。候補を決めた後は、`.github/workflows/` の変更のマージをリリースの公開まで待つ。変更をマージしたら、候補を main の新しいコミットに取り直し、実機確認をやり直す（R-5）。実機確認に合格したら、その候補について結果のコメントを一つ書く。コメントは、行頭から次の五行を一つずつ持つ（ほかの文は前後に書いてよい）。

  ```
  commit: <40 桁のコミットの SHA>
  nsis: <NSIS のファイル名> <SHA-256>
  msi-en-US: <英語の MSI のファイル名> <SHA-256>
  msi-ja-JP: <日本語の MSI のファイル名> <SHA-256>
  verdict: passed
  ```

  SHA-256 は 64 桁の 16 進で、前に `sha256:` を付けてもよい。R-5 のワークフローへは、このコメントの URL か id を渡す。
- **R-9 インストーラーの表示を日本語と英語から選べる** — NSIS（`*-setup.exe`）は一つで、始めに言語（英語・日本語）を選ぶ画面を出す。前の版を入れたことのある PC でも出し、そのときの初期値は前に選んだ言語である。静かに入れるとき（`/S`）は出さない。OS の言語がどちらでもないときは英語を使う。MSI は Tauri が言語ごとに別のファイルとして作るので、英語版（`*_en-US.msi`）と日本語版（`*_ja-JP.msi`）の二つを配る。

## 適用範囲

- このリポジトリの GitHub Actions（`.github/workflows/ci.yml`・`cd.yml`）と、R-5 のワークフローが走らせる `scripts/release-verified.mjs`。
- リリースを作るか、いつ作るかは人の判断であり、ここでは扱わない（扱うのは、作るときに何を付け、何を確かめてから公開するか）。インストーラーに同梱するものは [第三者のライセンス表記](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/third-party-notices.md) R-5 が持つ。

## 合格条件

- **R-1** — main へ向けた pull request で、R-1 の各段が走り、どれかが失敗すれば `CI` が失敗する。
- **R-3** — `check`・`bridge-node24`・`installer` のどれかが失敗・取消のとき、`CI` が失敗する。
- **R-5** — 今の候補の結果のコメントが CI の artifact と一致するとき、そのコミットの CI のインストーラーが付いたリリースが公開され Latest になり、タグはそのコミットを指す。コメントが無い、`acceptance` の issue に無い、member 以外が書いた、今の候補より前の候補の記録である、run が無い、artifact が期限切れ、ファイルが足りない、SHA-256 が合わない、タグが既にある、候補のワークフローのファイルが既定ブランチと違う、のどれでも、リリースは公開されず、作った下書きは残らない。ワークフローにビルドの段は無く、コミットと SHA-256 を入力に取らない。
- **R-6** — 同梱物が欠けたインストーラーでは `installer` が失敗する。成功した `installer` の run には、NSIS と英語・日本語の MSI を一つずつ持つ artifact が残り、main への push の run では 30 日、pull request の run では 7 日残る。
- **R-7** — path で依存する crate の `Cargo.toml` だけが変わり、依存する側の `Cargo.lock` が古いままの pull request で、その lock の名前が出て `check` が失敗する。
- **R-8** — `acceptance` issue の本文に `candidate:` の行が一つあり、合格した候補の結果のコメントに `commit:`・`nsis:`・`msi-en-US:`・`msi-ja-JP:`・`verdict: passed` の行がある。
- **R-9** — 前の版を入れたことのある PC でも、`*-setup.exe` の始めに言語を選べ、日本語と英語のどちらでも最後まで入る。日本語の MSI の画面が文字化けせず日本語で出る。英語の MSI で入れた版に日本語の MSI を上書きすると、アプリの一覧に一つだけ残る。

## 確認方法

R-1〜R-6 のテストと、R-7 の一つめのテストは `.github/workflows/ci.yml`・`cd.yml` の書き方を読んで照合する。ワークフローそのものを走らせて試すものではない。R-5 の照合と公開の順番は、`scripts/release-verified.mjs` を偽の `gh` で走らせて確かめる。

- **R-1** — `sidecar/test/ci-cd.test.mjs`「ci-cd R-1: CI runs every check the requirement names on Windows, on push to main and on pull requests to main」。モデルを呼ばないことは、各試験の作りのうち API キーを外すことだけ見る。
- **R-2** — `sidecar/test/ci-cd.test.mjs`「ci-cd R-2: the webhook bridge test runs again as its own job on Node 24」。
- **R-3** — `sidecar/test/ci-cd.test.mjs`「ci-cd R-3: the CI gate waits on every other job and fails unless each succeeded」。ブランチ保護が求めるのが `CI` だけであることは未（リポジトリの外の GitHub の設定で、テストから読まない）。
- **R-4** — `sidecar/test/ci-cd.test.mjs`「ci-cd R-4: CI follows stable Rust, and the Rust caches are keyed by the installed version」。
- **R-5** — `sidecar/test/ci-cd.test.mjs`「ci-cd R-5: the release is started by hand, builds nothing and runs the verified release script」（入力にコミットと SHA-256 が無いことを含む）、`sidecar/test/release-verified.test.mjs`（偽の `gh` で、一致したときに下書き・添付・公開の順で進むこと、記録・issue・候補・artifact・ワークフローのファイルの各失敗で公開も添付もせず下書きを消すこと、ワークフローのファイルの違いでは違うファイルの名前と直し方を出し、既定ブランチにだけあるファイルでは止めないこと）。本物の GitHub の上でリリースが作られることは未（リリースを作らないと走らない。最初のリリースで確かめる）。
- **R-6** — `scripts/check-bundle.mjs`（ジョブそのもの）。保存期間は `sidecar/test/ci-cd.test.mjs`「ci-cd R-6: push-to-main runs keep the installers artifact longer than pull request runs」。
- **R-7** — `sidecar/test/ci-cd.test.mjs`「ci-cd R-7: CI checks the Cargo.lock files before any other cargo step」、「ci-cd R-7: the lock check finds every tracked Cargo.lock itself and names the ones that are out of date」（作った git リポジトリで `scripts/check-cargo-locks.mjs` を走らせる。cargo が要る）。このリポジトリの lock は、CI の `check` の段そのものが確かめる。
- **R-8** — 書式は `sidecar/test/release-verified.test.mjs` が R-5 の照合を通して確かめる（行が欠ける・二つある・判定が `passed` でない・候補が違う、で失敗する）。各リリースの `acceptance` issue がこの形で書かれていることは未（issue の記録であり、テストから読まない）。
- **R-9** — 設定は `sidecar/test/ci-cd.test.mjs`「ci-cd R-9: the setup asks for English or Japanese, English first, and an MSI is built in each」と「ci-cd R-9: the setup asks for the language even where an earlier version was installed」（インストーラーに読み込ませるファイルの定義を見る）。二つの MSI ができることは `scripts/check-bundle.mjs`（`installer` ジョブ）。画面の表示と、言語の違う MSI の上書きは未（実機で入れて確かめる。リリース候補の受入テストで行う）。

## 実現

- [src-tauri/tauri.conf.json](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/tauri.conf.json) — インストーラーの言語（`bundle.windows`）
- [src-tauri/nsis/hooks.nsh](https://github.com/Liplus-Project/pullcept/blob/main/src-tauri/nsis/hooks.nsh) — 前の版があっても言語を選ぶ画面を出す定義
- [.github/workflows/ci.yml](https://github.com/Liplus-Project/pullcept/blob/main/.github/workflows/ci.yml) — `check`・`bridge-node24`・`installer`・関門の `CI`、Rust の版とキャッシュの鍵
- [scripts/check-bundle.mjs](https://github.com/Liplus-Project/pullcept/blob/main/scripts/check-bundle.mjs) — インストーラーの中身と起動の検査
- [scripts/check-cargo-locks.mjs](https://github.com/Liplus-Project/pullcept/blob/main/scripts/check-cargo-locks.mjs) — `Cargo.lock` の検査
- [.github/workflows/cd.yml](https://github.com/Liplus-Project/pullcept/blob/main/.github/workflows/cd.yml) — 手で始めるリリースのワークフロー
- [scripts/release-verified.mjs](https://github.com/Liplus-Project/pullcept/blob/main/scripts/release-verified.mjs) — CI の artifact の取り出し、SHA-256 とワークフローのファイルの照合、下書き・添付・公開
