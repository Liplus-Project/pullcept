# 開発とテストの構成

コードをどこに置けば確かめられるか、テストと試験の置き場、依存とビルドの手当て、部屋の往復が成立しないときの切り分けをまとめる。各機能が何を満たし、どのテストで確かめるかは `docs/requirements/` の各ページの「確認方法」が持つ。CI で何を走らせるかは [CI と配布のビルド](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/ci-cd.md) が持つ。今の形を選んだ理由は [開発と配布の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/development-decisions.md) が持つ。開発環境の用意とビルドの手順は [README](https://github.com/Liplus-Project/pullcept/blob/main/README.md) にある。

## 判断は tauri に依らない crate に置く

`src-tauri` の単体テストは、テストバイナリが tauri の依存の木全体をリンクし、そのビルドを待たなければ走らない。そこで `src-tauri/src/` には tauri の `State` / `AppHandle` に触れる部分だけを残し、読んで確かめられない判断（二人が同時に呼んだときの順序、照合の裏返しとしての削除、人の設定ファイルの書き換え）は tauri に依らない crate に置いて、走らせて確かめる。`src-tauri` 側に純粋な判断を書き足すと、それだけを手早く走らせて確かめることができなくなる。

| crate | 持つもの | `src-tauri` 側に残るもの |
|---|---|---|
| [crates/mcp-config](https://github.com/Liplus-Project/pullcept/tree/main/crates/mcp-config) | `.mcp.json` の登録と起動フラグの検査、会話の記録の在り処、ステータスラインのアドレスと行に載せてよい語、種別ごとの CLI の作法と保存済みアカウントの移行、Codex の起動・rollout の読み方（`codex::status`）・利用上限の状態（`codex::limit`）、許可待ちの席への預かり（`prompt_hold`）、Claude Code の席の hook による様子、スマホ接続の保存先（`codex::remote`） | `codex_status.rs`・`codex_limit.rs`・`hook_activity.rs` は席と見張りの寿命、問い合わせのプロセス、部屋への知らせ、席ごとの錠と端末だけ |
| [crates/room-floor](https://github.com/Liplus-Project/pullcept/tree/main/crates/room-floor) | 床の判定と刻印、宛先の並び、本文の `@名前` の照合と除去 | `room.rs` は判定を既存のロックの内側で呼び、結果をフレームとイベントへ載せるだけ |
| [crates/topic-index](https://github.com/Liplus-Project/pullcept/tree/main/crates/topic-index) | トピックの形・索引の読み書き・ディレクトリとの照合・削除・題の生成、発言の SQLite への追記と読み出しと検索、旧い `.jsonl` の取り込みと退避、添付の保存と名前、作業記録のファイル | `room_log.rs` はパスの解決（`app_data_dir`）、索引の read-modify-write のロック、画面へのイベント、`Post` から行への写像、部屋のディレクトリの外にある旧いログの移し入れ |
| [crates/terminal-input](https://github.com/Liplus-Project/pullcept/tree/main/crates/terminal-input) | 端末へ打つ文字列（札と本文）、`role` の決め方、打つ先の端末、端末ペインのキーからの打ちかけの読み | `pty.rs` の保留の列（PTY の状態に触れる） |
| [crates/account-env](https://github.com/Liplus-Project/pullcept/tree/main/crates/account-env) | アカウントの環境変数の欄の解析・マスク・DPAPI の暗号化と復号 | — |
| [crates/character-file](https://github.com/Liplus-Project/pullcept/tree/main/crates/character-file) | アカウントのキャラのファイルの場所・検査・読み書き | — |
| [crates/post-link](https://github.com/Liplus-Project/pullcept/tree/main/crates/post-link) | 発言のリンクが開いてよいものの判定 | `post_link.rs` は開く操作だけ |
| [crates/webhook-bridge](https://github.com/Liplus-Project/pullcept/tree/main/crates/webhook-bridge) | ブリッジへ書く行、ブリッジから来る行の読み分け、通知を入れる部屋の判定 | `webhook.rs` |
| [crates/mcp-servers](https://github.com/Liplus-Project/pullcept/tree/main/crates/mcp-servers) | アプリ自身の MCP サーバの設定ファイルの読み書き、欄の読み方、ログの保持、エントリごとのアカウント | `app_mcp.rs` |
| [crates/codex-remote](https://github.com/Liplus-Project/pullcept/tree/main/crates/codex-remote) | 席の関所と共有の Codex 接続の制御の経路 | `codex_remote.rs` |

アカウント設定の型は `src-tauri/src/config/account.rs` に置き、tauri に依らない `crates/mcp-config/tests/account_config.rs` が同じソースを読み込んで確かめる。種別の名前は画面と共有する列挙のものであり、crate には呼ぶ側から渡して、二つ目の綴りを置かない。

## 画面のコードの分け方

- `src/main.ts` は組み立てだけを持つ：DOM の要素の取得、部分どうしで共有する状態、`main()` の起動とリスナーの結線、各部分の factory の生成。
- 画面の部分ごとの描画と操作は `src/screen/` に、`src/styles/` の CSS と同じ単位で置く：`base`（ボタンの絵・話し手の色相・時刻の書き方）、`titlebar`（部屋の見出し・窓のボタン）、`layout`（左右の面の開け閉め）、`room`（部屋のスクロールと会話面の下の一行）、`messages`（発言の描画・許可の確認・宛先の待ち・リンクとコード・添付の表示）、`composer`（宛先の候補・添付・送信）、`diagnostics`（診断面）、`topics`（トピックの一覧）、`participants`（アカウントの一覧・行のメニュー・参加）、`end-confirm`（席とアプリの終了の確認）。`base.ts` は `main.ts` の名前を読まないので普通の export であり、他は `create…(deps)` の factory で、`main.ts` に残る名前は `deps` を通して読み書きする。
- 端末・選択中の席・トピックごとの選択・席の読み戻し・PTY の購読と破棄・出力の静けさの時計・起動と再開と終了・席の統計と様子の適用は `src/session-controller.ts` の factory が持つ。外へ渡すのは照会と操作であり、内部の Map は渡さない。破棄済みの席へ遅れて届く PTY の callback と、購読待ちの間に破棄された席の listener もここで拒否・解除する。
- 席の表示語と使用量の判定は `src/seat-status.ts` の純粋関数が持ち、部屋が返事を待っているかは呼ぶ側が渡す。
- アカウントの窓の draft・環境変数の描画・画像の仮編集・キャラのファイルの競合確認・起動のプレビュー・MCP の欄は `src/account-dialog.ts`、表示の寸法の保存と復元とキー操作は `src/display-settings.ts` が持つ。共通の型は `src/contracts.ts` に置く。保存するアカウントの一覧は `main.ts` の設定であり、窓は必要な読み書きと再描画だけを依存として受け取る。端末の文字サイズは `session-controller.ts` の操作へ渡す。
- 入力欄のエディターの送る文字列と読み戻し、貼り付けとコピー、キーに結ぶコマンド、枠の見つけ方（`findCodeFences`・`splitCodeFences`）は `src/composer.ts` に、ページの無い所で走る形で置く。カーソルが見えている最後・最初の行にあるか（折り返しを数えるため画面が要る）だけは呼ぶ側から渡す。
- 各 factory は `main.ts` を import せず、import そのものは DOM に触らない。結線は `main.ts` の初期化の順で呼ぶ。

## テストの置き場

| 置き場 | 何を走らせるか |
|---|---|
| 各 crate の `cargo test` | 上の表の判断。実際に走らせて結果を見る |
| `sidecar/test/*.test.mjs`（`npm run sidecar:test`） | サイドカーの往復（偽の部屋ソケットを立てて両面を動かす）、ステータスラインのスクリプト（アプリへ届く body と端末へ出る一行の両方を読む。送る側が壊れても端末の一行は出て、一行が空でも body は届くため、片方では足りない）、インストール済みの webhook のブリッジ（ループバックの偽の Worker と空の home のトークンファイルで動かし、ネットワークと本物のトークンに触れない）、画面のモジュール（`tsx` の `tsImport` で実際のモジュールを読み、端末・イベント・DOM の境界を代役にする。`messages.ts` の factory の中の関数は TypeScript の AST から取り出して走らせる）、アプリのコマンドの権限、ファイルから読める画面の要求（`screen-static.test.mjs`：アイコン、窓の設定と権限、端末の WebGL のパッチ）、第三者のライセンス表記、開発版の再起動スクリプト（偽のクローンへ `-DryRun` で走らせ、`target-dir` を読むこと・ログを書くこと・クローンでないフォルダーを拒むことを見る。プロセスの終了と `tauri dev` の起動は走らせない）、CI と配布のワークフローの書き方（`.github/workflows/*.yml` を読んで照合する。#677） |
| `tests/*.browser.test.mjs`（`npm run preview:test` など） | 製品の `index.html` とスタイルを headless の Edge / Chromium と一時プロファイルで開く |
| `src-tauri` の単体テスト（`node scripts/test-tauri-codex.mjs`） | 席の起動・PTY・部屋の WebSocket・`session-stats` など、tauri の境界。走らせるのは名前に `requirements_tests::` を含むもの |
| `scripts/window-icon-check`（`cargo run`） | 大きいアイコンの設定（[アプリのアイコン](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/app-icon.md) R-3） |

画面のテストは実際の CLI も Tauri も起動しない。キーと描画（Enter で送ること、入力規則、日本語入力など）は実機で見る。

### 画面の要求の試験

`tests/screen-app.mjs` を読み込む試験は、vite の開発サーバで `index.html` をそのまま開き、`window.__TAURI_INTERNALS__` を差し替えて、Tauri のコマンドとイベントを偽の答えで受ける。テストの間だけ `src/main.ts` のモジュールの中で式を評価する口（`window.appTest.run`）を変換で足し、席の起動や発言の描画を製品の関数で起こす。窓の操作は、コマンドの呼び出しまでを確かめる。実際の窓の移動・画面端への引き寄せ・Alt+F4・タスクバーの表示は実機で見る。独立ウィンドウの帯は `tests/html-preview-window.browser.test.mjs` が `html-preview.html` を開き、窓の操作の移動を route で止めて数える。

### tauri の境界の試験

`scripts/test-tauri-codex.mjs` は、GNU のテストバイナリの横に WebView2 の loader を置き、テスト用の作業先と、固定版の Codex か合成の CLI を使う。Claude Code の席は Node.js の合成の CLI を実際に起動し、hook・ステータスライン・許可の要求を部屋のポートへ送って確かめる。手元で走らせるときも、CI と同じ Node・Rust・Codex の版と `npm ci` を使う。

アプリの知らせをこの試験で読むときは `Events`（`src-tauri/src/codex_requirement_tests.rs`）を使う。tauri は、別のイベントを渡している間に出たイベントを待ち行列に入れ、次に聞き手のあるイベントが出るまで渡さない（tauri 2.13.1）。`Events` は読む前にその待ち行列を渡させる。

Claude Code の席の会話の記録を実機の確認の証拠にする時は、アプリを起動する環境から `CLAUDE_CODE_CHILD_SESSION` を外す。付いたままだと、起動した CLI は会話の記録を残さない（2026-08-30 に見た動き。今の版では確かめ直していない）。アプリはこの変数を外さない。

### HTML のプレビューの試験

`npm run preview:test` は Windows の通常の Edge の配置から実行ファイルを探し、別の配置では `PREVIEW_BROWSER` で指す。ブラウザが無ければ skip せずに失敗する。CI に入っている。製品の Markdown の描画・プレビューの制御・文書の組み立て・独立ウィンドウの文書を動かし、投稿の処理を始める前から要求を見張る。CSP が止めた試行は DevTools に出ても通信の成立とは数えず、外部 scheme は CSP による失敗、local file は opaque frame による失敗であることを別に検査する。`PREVIEW_SCREENSHOTS` を指すと最後に横の領域と独立ウィンドウの画像を保存する。

実際の native の窓は `src-tauri/examples/html-preview-check.rs` と `tests/html-preview.native.test.mjs` で調べる（手で走らせる。CI には入れない）。部屋・設定・relay・アカウント・PTY を起動せず、テスト専用の識別子・一時 WebView2 profile・隠した窓・専用の debug port を使い、製品のコマンドを通す。見るのは、独立ウィンドウの生成・使い回し・最上位の移動の拒否・invoke の ACL の拒否、枠の中のスクリプトが動くこと、帯の操作（標準の枠が無いこと、窓の題、最大化、ダブルクリックで元に戻す、最小化、閉じる）、横の領域の子ビューの生成と同じ拒否、本体を閉じるとプロセスが終了コード 0 で終わることである。

```
cargo build --manifest-path src-tauri/Cargo.toml --example html-preview-check --target x86_64-pc-windows-gnu
node --test tests/html-preview.native.test.mjs
```

Common Controls 6 を求める manifest は tauri-build が example にも埋め込むので、横に manifest を書く必要は無い。帯を掴んでの移動と画面端への引き寄せは実際のマウスの押下が要り、この harness では確かめられない。最小化した窓を最大化のボタンで戻すことも確かめられない（窓を隠して走らせ、tao 0.38.0 は隠れた窓を最大化しないため）。本体は、アプリが閉じるときと同じ、main に許可済みの `plugin:window|destroy` で閉じ、拒まれればその理由で失敗する。

## 手で走らせる Codex の試験

通常の CI はモデルも利用者の認証も使わない。実際の CLI を使う試験は、下に断ったものを除いて手で走らせる。実モデルの手動 fixture のほかは、新しい一時の `CODEX_HOME` と fixture だけを使い、会話を作らずモデルを呼ばない。

- **実際の CLI の探索** — `PULLCEPT_TEST_CODEX_BIN` に隔離した 0.160.0 以上の実行ファイルを指し、`node --test sidecar/test/codex-runtime.test.mjs` を走らせる。Windows では空白を含むパスの `.cmd` shim を通した起動も見る。`npm run sidecar:test` では skip する。
- **キャラ選択の native 検証** — 同じ変数で `node --test sidecar/test/codex-character-native.test.mjs`。Windows で `PULLCEPT_TEST_CODEX_PTY=1` も置くと `crates/codex-character-probe` をビルドし、アプリと同じ patched portable-pty と `cmd /C call` の配送を測る。
- **共有の Codex 接続** — `crates/codex-remote` の `tests/native_shared.rs` は `CODEX_TEST_NATIVE` に CLI を指したときだけ走る。CI は `scripts/test-codex-shared.mjs` で固定版の CLI を指して走らせる（この一つだけは CI に入っている）。
- **実モデルの手動 fixture** — `sidecar/test/codex-live.mjs` は相手が mock の部屋であり、実際の Pullcept の部屋とは別である。`PULLCEPT_PROBE_BIN` に隔離した CLI、要るなら `PULLCEPT_PROBE_AUTH` にコピー元の `auth.json`、`PULLCEPT_PROBE_ROOT` に専用の出力先を指し、対話の端末で `node sidecar/test/codex-live.mjs` を走らせ、フォルダーと専用の hook 一件を信頼する（`PULLCEPT_PROBE_RESUME` に id を指せば再開を試す）。コピー元は変えない。出力先の既定 `.codex-live-evidence/` は検証用の認証のコピーを含みうるため gitignore で外し、PR に含めない。`evidence.json` は fixture の部屋の通信と会話 id だけを持ち、端末の出力と資格情報を持たない。

## 依存とビルドの手当て

- **`@xterm/addon-webgl` へのパッチ** — `package.json` の `postinstall` が `scripts/patch-xterm-webgl.mjs` を走らせ、`node_modules/@xterm/addon-webgl/lib/` の `addon-webgl.mjs` と `addon-webgl.js` の、ブロック要素を塗る `fillRect` の呼び出しを四辺を整数ピクセルへ丸める形に書き換える（[診断面](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/terminal-pane.md) R-7）。版は `0.19.0` に固定し（`^` を付けない）、スクリプトも版を確かめる。書き換える箇所はその版の圧縮済みの文字列を目印に探し、版が違うか目印がちょうど一つ見つからなければ失敗して、`npm install` / `npm ci` も失敗する。印 `/*pullcept#278*/` があれば何もしない。`--ignore-scripts` では当たらない。パッチを取り込んだクローンでは `npm install` を一度走らせ、開発サーバを止めて `node_modules/.vite` を消してから起動し直す（Vite の事前の束にパッチ前のアドオンが残り、パッチの有無は Vite が束を作り直すかの判定に現れないため）。
- **`src-tauri/Cargo.toml` は LF** — 根の `.gitattributes` が `src-tauri/Cargo.toml text eol=lf` を置く。Tauri CLI は `tauri dev` / `tauri build` のたびにこのファイルの features を設定に合わせ、中身が変われば LF で書き戻すため、CRLF で取り出していると改行まで変わる（tauri-cli 2.11 までは改行の違いだけでも書き戻し、`git status` に `M` が出て `git pull` が止まった）。属性を取り込んだ直後に `M` が残れば `git add --renormalize src-tauri/Cargo.toml` を走らせる（索引だけを書き直す）。`git checkout -- src-tauri/Cargo.toml` はファイルを書き換え、動いているアプリの作り直しと再起動を起こすので使わない。
- **Rust は stable** — CI は走った時点の stable を使い、キャッシュの鍵に入った版を含める（[CI と配布のビルド](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/ci-cd.md) R-4）。`src-tauri` のテストと harness を GNU ターゲットで走らせる `check` ジョブは、host も GNU（`stable-x86_64-pc-windows-gnu`）にする。手元で走らせるときも同じにする。resource のコンパイラーは build script の host で決まり、MSVC の `rc.exe` が書く形を GNU のリンカーは読めず、`file format not recognized` で落ちるためである。
- **第三者のライセンス表記** — 画面のライブラリか Rust の crate を足すか版を上げたら、作り直す（[第三者のライセンス表記](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/third-party-notices.md) R-6。起点・許すライセンス・例外はそのページが正）。
- **アプリのアイコン** — 絵を変えたら根で `npm ci` の後に `npx tauri icon src-tauri/app-icon.svg -o src-tauri/icons` を走らせ、出た全部（`bundle.icon` が指す物、Windows ストア用の `Square*`・`StoreLogo.png`、`android/`、`ios/`）を一緒にコミットする（[アプリのアイコン](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/app-icon.md)）。`ios/` だけは `tauri icon` が既定の白地を敷く。
- **開発版の再起動** — `scripts/restart-pullcept.ps1` の使い方は [README](https://github.com/Liplus-Project/pullcept/blob/main/README.md) にある。

## 往復が成立しないときの切り分け

上流から順に見る。各段は下流の前提であり、順を飛ばさない。

1. **部屋ソケットが待ち受けているか。** 右の面の「詳細」に `127.0.0.1:<port>` が出ていなければ、以降はすべて成り立たない。
2. **セッションが生きているか。** 選んだ席のセッションの行が `終了（終了コード N）` なら CLI が落ちている。理由は「端末」を開いた先に残る。CLI が確認の画面で止まっていれば、端末へ直接答える。
3. **サイドカーが繋がったか。** アカウントの一覧のその行から「未起動」が消えたかを見る。一覧には起動していないアカウントも並ぶため、名前が出ていること自体は接続の根拠にならない。端末に `room socket: connected as "<name>"` があるかを見る。`room socket: not joining:` が出ていれば、そのサイドカーを起動した CLI はそのアカウントとして起動されていない（[他の部屋の登録を起動しない](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/sibling-registrations.md)）。
4. **サイドカー単体が壊れていないか。** `npm run sidecar:test` を走らせる。通ればサイドカーではなくアプリの側に絞れる。
5. **登録が効いているか。** `Codex CLI` の席の登録は起動の行にだけある（[Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md) R-2）。`Claude Code` と `CLI（汎用）` の席では、作業ディレクトリの `.mcp.json` に `pullcept-room-<slug>-<hash>` があるかを見る（鍵はアカウントとトピックの id から決まり、どのアカウントのものかはエントリの `PULLCEPT_AGENT_NAME` で読む）。走る行の `--settings` の `enabledMcpjsonServers` がその鍵を名指していなければ、CLI は「New MCP server found」の確認で止まる。他のアカウントのエントリはファイルに残っているのが正しく、走る行の `disabledMcpjsonServers` で起動を止めている。名簿に同じ参加者が二人出るときは、ファイルではなくその行を見る（[部屋のサーバの登録](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-registration.md)）。
6. **端末を読まなくするフラグが無いか。** 起動オプションに `--print`（`Claude Code` の席では `-p` も） / `--input-format` / `--output-format` があれば起動はエラーで止まる（[起動オプション](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/launch-options.md) R-9）。
7. **発言が端末へ打たれているか。** 端末に一行目が `[pullcept]` の入力が現れるかを見る。現れなければ、その席がその部屋で走っているかと、人が入力欄に打ちかけていないか（打ちかけの間は保留される）、`Claude Code` の席なら許可の画面で止まっていないか（待ちが終わるまで預かる）を見る。
