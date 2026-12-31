# 画面の構成

画面（Tauri の webview）を支える部品、アプリから画面へ流れるもの、画面が持つ状態、HTML のプレビューの隔て方、使うライブラリをまとめる。各機能が何を満たすかは `docs/requirements/` の各ページが持つ。部屋の側の構成は [部屋の構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/room-architecture.md) が持つ。

## 割り付け

```
窓
├── タイトルバー（最上段）: アイコン / トピックの開閉 / トピック名・人数 / 端末 / 設定 / アカウントの開閉 / 窓の三つのボタン
├── 左: トピックの一覧（#history）
├── 中央（#conversation）
│   ├── #room-frame: 会話面（#room）と「最新の発言へ」
│   ├── 会話面の下の一行（#room-busy）
│   ├── 診断面（#diagnostics）: 端末のタブと端末
│   ├── 入力欄（#composer）
│   └── 状況行（#status）
├── HTML のプレビューの横の領域（開いている間。中身は子ビューが描く）
└── 右: アカウントの一覧（#participants）: 一覧 / 状態 / TODO / 詳細
```

ダイアログ（設定・アカウント・セッションの終了・アプリの終了・トピックの削除・添付画像の大きな表示・投稿の詳細）は webview の中の `<dialog>` で出す。`window.confirm` はどこにも使わない。

## 部品

| 部品 | 持つもの |
|---|---|
| [index.html](https://github.com/Liplus-Project/pullcept/blob/main/index.html) | すべての面とダイアログの要素 |
| [src/main.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/main.ts) | 起動、アプリの事象の購読、各部品の配線、左右の面の開閉と `config.json` への保存 |
| [src/screen/](https://github.com/Liplus-Project/pullcept/tree/main/src/screen) | 面ごとの描画（`messages`・`room`・`composer`・`topics`・`participants`・`titlebar`・`diagnostics`・`end-confirm`・`layout`・`base`） |
| [src/session-controller.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/session-controller.ts) | 端末（xterm.js）の生成と破棄、出力と沈黙の観測、セッションの値 |
| [src/seat-status.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/seat-status.ts) | 席の様子の語の優先 |
| [src/composer.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/composer.ts) | 入力欄のエディター、`findCodeFences`、色分け |
| [src/markdown.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/markdown.ts) | 発言の Markdown と Mermaid |
| [src/html-preview.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/html-preview.ts)・[src/html-preview-document.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/html-preview-document.ts)・[src/html-preview-host.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/html-preview-host.ts) | HTML のプレビュー |
| [src/participant-details.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/participant-details.ts) | 作業と判断待ちの欄 |
| [src/display-settings.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/display-settings.ts) | 設定メニューの「表示」と三つの寸法の軸 |
| [src/sidebar-resize.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/sidebar-resize.ts) | 左右の面の幅のつまみ |
| [src/account-dialog.ts](https://github.com/Liplus-Project/pullcept/blob/main/src/account-dialog.ts) | アカウントの窓 |
| [src/styles/](https://github.com/Liplus-Project/pullcept/tree/main/src/styles) | 面ごとの CSS。トークンは `base.css`、動きは `motion.css` だけに置く |

## アプリから画面へ流れるもの

画面はアプリの事象を購読して描く。画面が自分で部屋の状態を推し量ることはしない。

| 事象 | 画面がすること |
|---|---|
| `room-message` | 会話面に行を足す（トピックの id で表示中のトピックかを見る） |
| `room-participants` | 名簿を受け取り、アカウントの一覧・人数・宛先の候補を描き直す |
| `room-topics` | トピックの一覧を描き直す |
| `session-stats` | セッションの値・使用率・「制限中」を更新する |
| `seat-activity` | 席が知らせる様子（Codex の app-server、Claude Code の hook）を更新する |
| `permission-request` / `permission-resolved` | 許可の確認のカードを出す・終わらせる |
| `work-status-changed` | 作業と判断待ちの欄を読み直す |
| `room-log-error` | ログの追記の失敗を状況行に出す |
| `room-ready` | 部屋ソケットの待ち受けを「詳細」に出す |
| `pty-data-{id}` / `pty-exit-{id}` | 端末へ書く、終了を扱う（頼んだ終了かどうかは `requested`） |

画面からアプリへは Tauri のコマンドで頼む（`room_post`・`room_join`・`start_session`・`kill_pty`・`save_config`・`open_post_url` など）。アプリのコマンドは本体の webview の capability だけが許す。

## 画面が持つ状態

| 置き場 | 鍵 | 中身 |
|---|---|---|
| `config.json`（アプリ） | `panels` | 左右の面の開閉 |
| `localStorage` | `pullcept.room-font-size` / `pullcept.terminal-font-size` / `pullcept.terminal-cursor-style` / `pullcept.ui-scale` | 三つの寸法の軸と端末のカーソル |
| `localStorage` | `pullcept.sidebar.{面の id}` | 左右の面の幅 |
| `localStorage` | `pullcept.local-account` | この画面の人のアカウントの id |
| `sessionStorage` | `pullcept.diagnostics-open` | 診断面の開閉（再読み込みを越える） |
| メモリ | — | 宛先の記録、出力と沈黙の時計、席の様子、TODO・状態・詳細の折りたたみ、描いた `message_id` |

画面の設定（寸法・幅）は参加者の属性ではなく、この窓のものである。部屋の名簿・席・索引の写しは画面が持つが、閉じてよいかなどの判定には使わず、アプリへ問い直す。

## 寸法の三つの軸

会話面の文字サイズ（`--room-font-size`）、端末の文字サイズ（xterm.js の `fontSize`）、UI 全体の大きさ（`:root` の `--ui-scale`）の三本は独立しており、互いに相対で乗らない。会話面は UI の倍率を割り戻す。端末は `px` で持ち、変えるたびに `fit` で桁数と行数を測り直してセッションへ伝える。範囲は継承ではなく、カスタムプロパティを載せる要素で決める。

## 端末と部屋

端末は CLI を映す表示器であり、部屋の発言の出所ではない。部屋に並ぶ発言は、画面の入力欄・`say_to_room`・アプリが受ける通知からだけ来る。アプリは部屋の発言を端末へ打ち、端末ペインのキーから打ちかけの有無と許可への答えのキーだけを読む。CLI の出力を解析して発言を取り出す形（liplus-desktop の `stream_parser.rs`）は採らない。

## セッションの終わり

- **子の終了で見る。** ConPTY の擬似コンソールは、開いている限り出力のパイプの書き込み側を持ち続けるため、CLI が自分で終わっても出力は終わらない。アプリは子の終了を待つスレッドを別に立て、待ちが返ったらセッションを一覧から外し、ロックの外でインスタンスを捨てる。捨てると擬似コンソールが閉じ、出力を読むスレッドが終わりに着いて、受け取った出力を渡し終えてから `pty-exit-{id}` を出す。
- **頼んだ終了の印。** 止める経路（`kill_pty`・`kill_each`・`kill_all`）は、どれもセッションを一覧から外してから止める。待ちが返ったとき既に一覧に無いことが、頼んだ終了（`requested`）の記録であり、別の記録は持たない。終了コードが無いことは印にならない（頼んでいない終了でも取れないことがある）。一覧への登録を待つスレッドより先に済ませるのは、起動直後に終わる子を頼んだ終了と読まないためである。
- **木を落とすのは破棄。** インスタンスを捨てて master が閉じると、その ConPTY に繋がったプロセスが道連れになる。`TerminateProcess` だけでは木は落ちない。CLI が自分で終わった後にそのコンソールに残っていたプロセスも同じく終わる。

## 窓の枠

本体の窓は `decorations(false)` で開き、タイトルバーを画面が描く（`index.html` の `#titlebar`）。窓の題は設定ファイルの `app.windows[].title` で決まり、`index.html` の `<title>` は題に届かない（Tauri が文書の題を窓へ写すのは `on_document_title_changed` の受け手を置いたときだけであり、アプリはそれを置かない）。枠を外した窓の操作の多くは Tauri と tao が持ち、画面の側で足すのは三つのボタンと掴む帯の指定だけである。

- **大きさ変え。** tao は枠の無い窓にも窓の型（`WS_CAPTION`・`WS_SIZEBOX`・`WS_MAXIMIZEBOX`）を残し、`WM_NCCALCSIZE` で見える枠を消す。影を持つ窓（`shadow` は既定の `true`）は左・右・下に枠の厚みだけの見えない縁を残し、そこを引けば OS が大きさを変える。上の縁は、tauri-runtime-wry が webview の上に枠の厚み（`SM_CYFRAME`）だけの細い子窓を重ねて `HTTOP` を返す。最大化している間はその子窓を大きさ 0 にする。帯の上端の数ピクセルはボタンではなく上の縁である。
- **掴む帯。** `data-tauri-drag-region` は Tauri が webview に入れる `drag.js` が見る。押したところから上へ辿り、属性を持たないボタン・リンク・欄に当たれば掴まない。値 `deep` は、属性を持つ要素の中のどこを押しても掴む。一度押しで `start_dragging`（tao の `drag_window`。`HTCAPTION` を押した扱いを OS に渡すので、画面端へのスナップは標準の枠と同じ経路を通る）、二度押しで `internal_toggle_maximize` を呼ぶ。
- **スナップの配置の一覧。** 最大化ボタンに重ねて出る一覧は出ない。出すには最大化ボタンの上で `WM_NCHITTEST` に `HTMAXBUTTON` を返す窓が要るが、画面のボタンは webview の中の要素であり、その窓を持たない。
- **権限。** `core:default` に入るのは問い合わせと `internal_toggle_maximize` だけなので、`src-tauri/capabilities/default.json` に `core:window:allow-close`・`allow-minimize`・`allow-toggle-maximize`・`allow-start-dragging` を足している。
- **閉じる。** `@tauri-apps/api` の `close()` は OS の閉じると同じ `CloseRequested` を出し、画面はそれを `onCloseRequested` で受けて終了の確認を通す。閉じるのボタンから、問わずに壊す `destroy()` は呼ばない。Tauri は webview が `CloseRequested` を購読していれば自ら閉じるのを差し止め（`tauri::manager::window::on_window_event`）、`onCloseRequested` は受け手が `preventDefault` せずに戻った後に自分で `window.destroy()` を呼んで閉じるを完了させる。その `destroy` も ACL を通るため `core:window:allow-destroy` が要る。権限が無いと、拒否は画面に出ず、`✕` を押しても閉じない窓になる。
- **角と影。** `shadow` が `true` の枠の無い窓は、Windows 11 では角が丸くなり、DWM が 1 ピクセルの縁と影を描く。

## アプリのコマンドの権限

アプリの自作のコマンド（`src-tauri/src/lib.rs` の `invoke_handler` に並ぶもの）は、本体の webview からだけ呼べる。app manifest が無ければ、Tauri はローカルのオリジンからの invoke を capability に関わらず全部の自作のコマンドへ通し、WebView2 では Tauri の注入スクリプトが子フレームにも入るため、本体以外の文書からも端末への書き込みなどに届く。

- `src-tauri/build.rs` は `tauri_build::try_build` に `AppManifest::new().commands(APP_COMMANDS)` を渡す。`APP_COMMANDS` は `invoke_handler` の全コマンドの名前であり、build はそれぞれの `allow-<command>` / `deny-<command>` を `src-tauri/permissions/autogenerated/` に書き出す。生成物はコミットする。
- 許すのは `src-tauri/capabilities/default.json`（`webviews: ["main"]`）だけであり、全コマンドの `allow-<command>` を並べる。HTML のプレビューの独立ウィンドウと子ビューは IPC を使わず、capability を一つも持たない。
- capability はウィンドウ（`windows`）ではなく webview（`webviews`）で指す。Tauri は「webview が一致、または window が一致」で許すため、`windows: ["main"]` では本体ウィンドウにはめ込んだ子ビューにも届く。子ビューを作る `Window::add_child` のため、`tauri` に `unstable` feature を付けている。
- コマンドを足すときは、`invoke_handler`・`APP_COMMANDS`・`default.json` の三か所に同じ変更で足す。`default.json` に足し忘れたコマンドは本体からも ACL に拒否される。`sidecar/test/app-command-acl.test.mjs` が三つの一致と、`default.json` 以外の capability がアプリのコマンドを許していないこと、どの capability も本体のウィンドウ・独立ウィンドウ・子ビューのラベルに当たらないことを確かめる。

## HTML のプレビューの隔て方

- **横の領域は子ビュー。** 見出しとコード表示は本体の DOM に残し、中身の表示領域の上にだけ Tauri の child webview（ラベル `html-preview-pane`）を重ねる。本体のページの中に iframe を置くと main の権限で invoke が通ってしまうためである。子ビューは本体のページより常に手前に描かれるため、重なりうる要素（開いている `<dialog>`、`#account-menu`、`.lang-menu`）が開いている間は子ビューを隠す（`OVERLAYS`）。位置と大きさは物理ピクセルで `html_preview` コマンドの `pane` 引数として送り、変わったものだけを送る。位置と大きさは `getBoundingClientRect()` に `devicePixelRatio` を掛けて求め、領域の開閉・幅と窓の大きさの変化・コード表示への切り替え・重なる要素の開閉のたびに測り直す。隠すときは位置を持たない配置を送り、子ビューは文書を持ったまま隠れる。閉じる・トピックの切り替え・本体の起動と再読み込みでは空の文書を送って隠す。ここに無い浮く要素を横の領域に重ねるときは `OVERLAYS` に足す。
- **独立ウィンドウ。** `decorations(false)` で開き、capability を持たない。帯の操作は `/html-preview-window/{drag,toggle-maximize,minimize,close}` への移動として出し、窓の `on_navigation` が止めて Rust 側で行う（`start_dragging`、最大化、`minimize`、`close`）。「メインウィンドウで開く」も同じく `/html-preview-return` への移動であり、本体が止めて独立ウィンドウを閉じ、本体の画面へ事象（`html-preview-return`）で知らせる。掴む判定は `drag.js` が Windows で行うのと同じである。投稿の枠は自分の枠しか移動できず、その移動も `frame-src` で止まるため、枠からこれらの操作は起こせない。最大化の状態は窓の大きさが変わるたびに `eval` で知らせる。
- **固定の文書。** 独立ウィンドウと子ビューのトップ文書は固定の `html-preview.html`（子ビューは `?pane`）であり、投稿の文書へ移動しない。`?pane` では帯・注記・コード表示を描かず、枠だけを出す。文書・名前・コードは `window.eval` で JSON 文字列として渡す。受け取る側は、更新の合図より先に置かれていた文書も一度描く。`on_navigation` は固定の文書以外への移動を止める。
- **投稿の組み直し。** `parse5` で読み、静的な要素と表示用の属性だけを組み直す。インラインの script はその中の `<!--`・`<script`・`</script` の `<` を `\x3C` に置き換え、parse5 が閉じた位置で閉じる。`html` のインライン CSS は CSP より後の `html` ルールへ移す。そのため、元のインライン指定より詳細度が低くなる場合がある。`html` と `body` の `class`・`id` などの表示用の属性と、`body` のインライン CSS は残す。`html` のイベント属性は CSP より前に来るため残さない。
- **CSP と sandbox。** 文書の先頭に固定の CSP を置き、通信・画像・フォント・フレーム・フォーム・`base`・CSS の URL を禁止し、インラインの CSS と `script-src 'unsafe-inline'` だけを許す。投稿は opaque-origin の srcdoc iframe に入れ、sandbox は `allow-scripts` だけを足す。`allow-same-origin`・`allow-top-navigation*`・`allow-popups`・`allow-forms`・`allow-modals` は付けない。srcdoc の枠は `html-preview.html` の CSP も引き継ぐため、その `script-src` にも `'unsafe-inline'` がある。枠のスクリプトは自分の枠を `location` で移動でき、その可否は親の `frame-src` が決める。`html-preview.html` の `frame-src` は `about:` だけにする。
- **ACL。** Windows の WebView2 では Tauri の初期化スクリプトが枠の中にも入るが、子ビューにも独立ウィンドウにも capability が無いため invoke は拒否される。ACL は「webview が一致、または window が一致」で許すため、main の capability はウィンドウではなく本体の webview（`webviews: ["main"]`）を指す。専用の Rust コマンドは呼び出し元の webview のラベル `main` を確かめ、本体ウィンドウは `get_window` で引く。
- **ドロップの購読。** 子ビューに要る Tauri の `unstable` では本体の webview もウィンドウの子になり、ファイルのドロップは webview 宛てにだけ届く。入力欄へのドロップは `getCurrentWebview().onDragDropEvent` で受ける。

アプリのコマンドの権限の作りは上の「アプリのコマンドの権限」、ブラウザ試験と native 試験の範囲は [開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md#html-のプレビューの試験) にある。

## 使うライブラリとライセンス

- 入力欄：Tiptap（中身は ProseMirror）、lowlight、highlight.js。MIT か BSD-3-Clause である。
- 発言の描画：`marked`（MIT）と `mermaid`（MIT）と mermaid が使うライブラリ。MIT・ISC・BSD・Apache-2.0・Unlicense のどれかであり、`dompurify` は MPL-2.0 と Apache-2.0 の選択を Apache-2.0 で受ける。mermaid は 11 系を使う（12 系は EPL-2.0 の `elkjs` を直に引き込むため）。
- HTML のプレビュー：`parse5` とその `entities`（MIT）。
- 端末：`@xterm/xterm`・`@xterm/addon-fit`・`@xterm/addon-webgl`（MIT）。`@xterm/addon-webgl` にはインストール時にパッチを当てる（`scripts/patch-xterm-webgl.mjs`）。
- Tauri の API：`@tauri-apps/api`・`@tauri-apps/plugin-clipboard-manager`（MIT と Apache-2.0 の選択）。
- 線画の一部は Tabler Icons（MIT、`NOTICE.txt`）。

GPL など縛りの強いものは入れない。採用した版ごとの名前・ライセンス・著作権表示と本文は `THIRD-PARTY-NOTICES.txt`（`scripts/third-party-notices.mjs` が `package-lock.json` と各パッケージの LICENSE から作る）に、Windows 版に入る Rust の crate は `THIRD-PARTY-NOTICES-RUST.txt`（`scripts/rust-notices.mjs` が `cargo metadata` から作る。MPL-2.0 の crate は書き換えずに使うため名前を挙げて受け、ライセンスのファイルを持たない crate は `scripts/rust-licences/` から写す）にまとめ、`NOTICE.txt` と一緒にインストーラーに同梱する（`src-tauri/tauri.conf.json` の `bundle.resources`、要求は [第三者のライセンス表記](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/third-party-notices.md)）。

## 設計キャンバス

絵の正本は `design/` の元ファイルで、二枚のアートボードを置く。左（[`design/Main.dc.html`](https://github.com/Liplus-Project/pullcept/blob/main/design/Main.dc.html)）は今の画面を描いたもので、色と寸法は `src/styles/base.css` のライトの実値を写す。右（[`design/Vision.dc.html`](https://github.com/Liplus-Project/pullcept/blob/main/design/Vision.dc.html)）は初期の構想であり、基準ではない。実装の値を変えたら今の画面の絵も合わせる（[`design/README.md`](https://github.com/Liplus-Project/pullcept/blob/main/design/README.md)）。この UI は段階的に作り、機能と並行して改善する前提の暫定のものである。

## 機能と部品の対応

| 機能 | 画面（src） | アプリ・crate |
|---|---|---|
| [画面の人の行](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/own-posts.md) | `screen/messages.ts`・`screen/participants.ts` | — |
| [会話面の見た目](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/conversation-view.md) | `screen/messages.ts`・`screen/base.ts` | `topic-index`（`from_app`） |
| [タイトルバー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/titlebar.md) | `screen/titlebar.ts` | `capabilities/default.json` |
| [アプリのアイコン](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/app-icon.md) | — | `app-icon.svg`・`icons/`・`window_icon.rs` |
| [左右の面の開閉と幅](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/sidebars.md) | `main.ts`・`sidebar-resize.ts` | `config.rs`（`panels`） |
| [画面の色とボタンの形](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/screen-theme.md) | `styles/base.css`・`screen/base.ts` | — |
| [参加者ごとの色](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/participant-colors.md) | `screen/base.ts` | — |
| [入力欄](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/composer.md) | `composer.ts`・`screen/composer.ts` | — |
| [入力欄の添付](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/composer-attachments.md) | `screen/composer.ts` | `room_log.rs` |
| [発言の描画](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/post-rendering.md) | `markdown.ts`・`screen/messages.ts`・`composer.ts` | — |
| [会話の中の添付](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/post-attachments-view.md) | `screen/messages.ts` | `room_log.rs` |
| [発言の URL とパス](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/post-links.md) | `screen/messages.ts` | `post_link.rs`・`post-link` |
| [HTML のプレビュー](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/html-preview.md) | `html-preview*.ts`・`html-preview.html` | `html_preview.rs` |
| [会話面のスクロール](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-scrolling.md) | `screen/room.ts` | — |
| [動き](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/motion.md) | `styles/motion.css`・`screen/room.ts` | — |
| [トピックの一覧](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/topic-list.md) | `screen/topics.ts` | `topic-index` |
| [アカウントの一覧](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-panel.md) | `screen/participants.ts` | `room.rs`（名簿） |
| [セッションの値と使用率](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/session-facts.md) | `session-controller.ts` | `mcp-config`（`usage`） |
| [席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md) | `seat-status.ts`・`session-controller.ts` | `mcp-config`（`codex::activity`・`hook_activity`）・`codex_app_server.rs`・`hook_activity.rs` |
| [許可の確認](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/permission-prompts.md) | `screen/messages.ts`・`main.ts` | `mcp-config`（`permission_prompt`・`prompt_hold`）・`hook_activity.rs`・`room.rs` |
| [診断面](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/terminal-pane.md) | `session-controller.ts`・`screen/diagnostics.ts`・`screen/end-confirm.ts` | `pty.rs`・`portable-pty-patch` |
| [アプリの終了](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/app-quit.md) | `screen/end-confirm.ts`・`screen/titlebar.ts` | `pty.rs` |
| [アプリの二重起動](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/single-instance.md) | — | `single_instance.rs` |
| [会話面の文字サイズ](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/conversation-text-size.md) | `display-settings.ts` | — |
| [参加者の作業と判断待ち](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/participant-details.md) | `participant-details.ts`・`codex-plan.ts` | `work_status.rs` |
| [アカウントの窓の見た目](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-dialog-view.md) | `account-dialog.ts` | — |

`src-tauri` の単体テストは、名前に `requirements_tests::` を含むもの（`scripts/test-tauri-codex.mjs`、CI の「Test the native Codex seat requirements」）と `activity_probe.rs` のもの（CI の「Test activity probe bounds and process locking」）だけが CI で走る。画面の判断のうち CI で確かめるものは、`sidecar/test/` のテスト（画面のモジュールを Node で読む）と `tests/*.browser.test.mjs`（製品の `index.html` とスタイルを Chromium で開く）に置く（[開発とテストの構成](https://github.com/Liplus-Project/pullcept/blob/main/docs/system/development-architecture.md)）。
