# 起動とアカウントの判断の理由

アカウント・席の起動・席の報告・利用上限・スマホ接続について、今の形を選んだ理由と、採らなかった案を残す。何を満たすかは `docs/requirements/`、部品と約束は `docs/system/` の各ページが正であり、このページは要求を持たない。判断が変わったら、変えた変更の中でここも書き換える。アカウントの一覧・色・席の様子・診断面の理由は [画面の判断の理由](https://github.com/Liplus-Project/pullcept/blob/main/docs/records/screen-decisions.md) にある。

日付や CLI の版を書いた測定と調べは、その時の値である。後の版では確かめ直していない。

## アカウント

要求: [アカウント](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/accounts.md)、[既存設定からの移行](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/config-migration.md)

- **同一性を id に置く。** 起動ごとに名前を宣言する形では、動いていないアカウントに名前も色も持たせられない。id があれば、改名しても、名前が重なっても、誰かを見失わない。
- **新しいアカウントの名前は、重ならない番号を付ける。** 既定の名前のまま二つ作っただけで、同じ名前の参加者が並ぶのを避ける。UUID のような機械の名前にしないのは、人が宛先の候補から読んで選ぶためである。
- **どれが本人かは画面が持つ。** 本人であることはこの画面の性質で、アカウントの属性ではない。同じ設定を別の画面で開けば、本人は別になる。
- **本人は消せず、種別も変えられない。** 消せば部屋に居るための物が無くなり、種別を変えれば人の名前で CLI を起動できてしまう。
- **`admin` の行に開始を出さない。** 押して断られるまで分からない形にしない。
- **稼働中は種別を変えられない。** 走っている席の作業ディレクトリと起動オプションを、動いている最中に捨てることになる。
- **CLI の作法は人に書かせず、種別が一か所で持つ。** 起動オプションに `--session-id {session_id}` を手で書く形だった時、書いていないアカウントの id が「なし」になっていた（2026-09-17 の実機）。書き忘れた瞬間に黙って効かなくなる。種別ごとの分岐にしておけば、CLI を足す時の書き忘れはコンパイルが見つける。
- **`CLI（汎用）` には何も推測で載せない。** 載せる正しい形をアプリが知らない。
- **種別の移行のために、旧い種別の値を残さない。** 二度と書かれない値を、以後のすべての読み手が抱えることになる。
- **違う再開の行を持つアカウントは `CLI（汎用）` にする。** その行を表示するのは汎用の種別だけであり、見えも読まれもしない欄に人の書いた行を残さない。

## アカウントの窓

要求: [アカウント設定の保存](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-save.md)、[アカウントの窓の見た目](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-dialog-view.md)、[アカウントの画像](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-avatar.md)、[アカウントの削除](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-delete.md)、[キャラクターの本文の編集](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/character-file.md)

- **OS の別の窓にしない。** 一つの行為の途中の一段であり、別の窓は探し、動かし、アプリの裏へ失くす物になる。
- **保存の成否は窓の中に出す。** メイン画面の下の状況行は、窓の後ろに隠れる。
- **確認は窓の上に重ねる。** 窓を確認の面へ差し替えると、書きかけの欄を一度しまって戻す手順が要る。
- **項目は横のメニューで分ける。** 欄が増えて一度に読めなくなった。スクロールだけにするより、長い本文の欄が入っても探しやすい。
- **止める理由の項目へ切り替えてから焦点を置く。** 見えていない欄は焦点を受け取れない。
- **「環境変数」だけ見出しを上に置く。** 横に置くと、一行に一つ書く `名前=値` の幅がその分だけ減る。形は Claude デスクトップの「ローカル環境を編集」に倣った。
- **画像は `config.json` に入れない。** どのアカウントを保存しても、画像ごと読み書きすることになる。渡る物が常に 128×128 の PNG 一枚なので、元の画像の大きさには上限を置かない。
- **画像の名前で id を書き換える。** `mcp` のアカウントの id は人が手で書くファイルのエントリの名前から来るので、パスの区切りを含みうる。`%` も書き換えるので、二つの id が同じ名前にならない。
- **画像は `avatar` の値によらず削除で消す。** 残ったファイルを見つける物は無い。同じ名前のエントリで `mcp` のアカウントを作り直すと、同じ id になる。
- **キャラクター欄が空のアカウントは、同じファイルを着ている数に入れない。** 既定の名前は、Claude Code では `settings.json` の層、Codex では project の selector から決まり、本文の欄はそれを解かない。
- **Li+ の更新についての警告は置かない。** Li+ の更新は `.claude/output-styles/character_Instance.md` を無ければ作るだけで、ほかの名前には触れない。Codex 側の移行の helper も、既存の style があれば止まる（2026-10-06、Li+ の main `778d698` の原文）。Li+ の更新は `.claude/settings.json` を上書きするが、アプリはキャラクターを起動の行で渡すので関わらない。

## 環境変数

要求: [アカウントの環境変数](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-env.md)

- **最初の用途は三つである。** Li+ の cold-start の状態を席ごとに分ける `LI_PLUS_AGENT_KEY`、gh のログインを分ける `GH_CONFIG_DIR`、トークンを渡す `GH_TOKEN`。名前はアプリが固定しない。
- **`--settings` の `env` に載せない。** 起動の行とプレビューの両方に値が出る。
- **資格情報マネージャーでなく DPAPI を使う。** Claude デスクトップ（Electron の `safeStorage`）と同じ仕組みになる。アプリ固有の entropy は秘密ではないが、同じユーザーの別のプログラムが素の `CryptUnprotectData` で開くことを防ぐ。
- **DPAPI の無い環境で平文にしない。** 平文で置かないという約束が、その経路でだけ黙って外れる。
- **値の前後の空白は落とす。** 貼り付けたトークンの末尾の空白は、意図した値ではない。
- **片方だけの引用符は断る。** どちらの端が意図だったかを推測すると、誰も書いていない値が暗号化される。
- **隠し表示を書き換えた値は断る。** 実機で、先頭に `"` が付いたまま保存されたトークンの隠し表示から `"` だけを消して保存し、トークンが失われた。暗号化した後では元の値は戻らない。
- **表示に失敗した欄は読み取り専用にする。** 描かれなかった空の欄を「全部消した」と読むと、変数がすべて失われる。
- **開けない値があれば起動しない。** 宣言したトークンや設定の置き場を欠いたまま起動すると、CLI は別の誰かとして、何事も無いように走る。
- **アプリの変数の名前は保存で断る。** 起動の時に黙って上書きすると、設定したように見えて効いていない変数になる。`PULLCEPT_LAUNCHED_AS` を書けると、別のアカウントの登録を自分の CLI から着席させられる。
- **部屋の id もプロセスの環境に置く。** 部屋のトークンは同じ実行の部屋すべてで共有され、トピックを見分けない。登録はセッションを止めても残るので、同じアカウントの登録が `.mcp.json` に並ぶ。プロセスの環境しか読めない外部の hook は、アカウントと部屋の id の二つで自分の登録を選ぶ。

## 起動の行

要求: [起動オプション](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/launch-options.md)、[起動の行に載せられない値](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/launch-field-check.md)、[再開コマンド](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/resume-command.md)、[作業ディレクトリ](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/working-directory.md)

- **走る行を見せる。** 人が書いた行と走る行は違う。結果を見せる方が、違いを説明するより安い。切らずに折り返すのは、切れる末尾がアプリの足した `--settings`、つまり違いの中身だからである。
- **走る行は折りたたむ。** `--settings` の付いた行はとても長く、下の欄を押し下げていた。
- **同じフラグを二つ並べない。** `--settings`・`--session-id`・`--append-system-prompt` が二つある時に CLI がどちらを読むかを確かめていない。片方を落として起動すると、半分だけ効いた起動が動いたように見える。
- **`--settings` の JSON の中身は、`cmd.exe` から見て引用の外に立つ。** 引数の引用は中の `"` を `\"` に直すが、`cmd.exe` は `\` を逃がしと読まず `"` の数だけを数えるので、偶奇が反転する。ステータスラインのアドレスに `?room=…&account=…` を使った時は、`&` で行が切れ、どのアカウントも起動できなかった。だから人が書いた値も、アプリの値と同じ狭い集合で判定する。引用で包み直す案は、もう一度偶奇が反転し、行に触れるたびに数え直すことになるので採らない。
- **JSON の引用符そのものは、`cmd.exe /C` を通っても壊れない。** 子の `claude.exe` が受け取った `--settings "{\"outputStyle\":…}"` は、走らせた行と同じだった（2026-08-26 の実機でプロセスの引数を見た）。
- **コマンドと起動オプションは、狭い集合では判定しない。** Windows のパスは `\` を、フラグは `=` を、置換子は `{ }` を持ち、`cmd.exe` はどれにも反応しない。
- **起動オプションは欄ごと落とす。** 値だけを落とすと、フラグが次の引数（アプリが載せた物）を自分の値として取る。文字だけを抜くと、誰も書いていない行ができる。
- **コマンドと再開の行は落とさずに断る。** コマンドには「載せない」という逃げ道が無い。引数を落とした再開は再開ではなく、戻ったつもりで新しいセッションが立つ。
- **窓は知らせるだけで、保存は止めない。** `( )` を含むインストール先のように、その人に直せない場合もある。
- **CLI を名指す種別には再開コマンドの欄を出さない。** 答えのある問いに二つ目の答えを置くと、食い違いうる。汎用の種別で起動オプションと別の欄なのは、戻り方が起動と同じ呼び出しとは限らないためである。
- **再開の行にも起動オプションを載せる。** 載せていなかった時、`--dangerously-skip-permissions` を書いたアカウントが、出ていった時と別のモードで戻った（2026-09-26 の実機）。載せられるかは、戻り方の語と合わせる前に判定する。合わせてからでは、落ちる欄が戻り方の語を道連れにする。
- **汎用の種別の再開の行には足さない。** その行は人が書いた一行まるごとであり、その CLI の戻り方がオプションを受け取るかをアプリは知らない。
- **作業ディレクトリをアプリの cwd で補わない。** `npm run tauri dev` ではアプリの cwd が `src-tauri/` になり、セッションがそこで起動し、`.mcp.json` もそこへ書かれる。

## 部屋の道具の名とキャラクター

要求: [部屋の道具の名を起動時に渡す](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-tool-prompt.md)、[Claude Code の席のキャラクター](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-character.md)

- **道具の名は起動の行で渡す。** 2026-09-17 の実機では、道具の一覧とサイドカーの `instructions` は、席が何か道具を呼んだ後にまとめて届いた。部屋の発言だけで動く席にはその機会が無く、端末には答えを書き、部屋には何も返さなかった。道具を呼んで失敗したのではなく、在ることを知らなかった。2026-09-28 の Claude Code 2.1.283 では、道具を呼ぶ前の席にも `instructions` が届いていた。古い版で同じ状態に入らないよう、一文は残す。
- **作法の写しは置かない。** 起動のたびに払う長さが増え、一つ目から離れていく。一文は 100 トークン前後に収める。
- **`--append-system-prompt-file` を書いた行に足さない。** CLI が二つの併記を断って起動しない（CLI の文字列、2.1.273）。
- **hook 方式の Codex の席には渡さない。** `-c developer_instructions=…` は、CLI の全部の層で決まった指示を置き換える。一文を足すには、起動のたびに有効な指示を読み、全文を行に載せ直すしかない。読み取りの二回の実行と、その失敗による起動停止が増え、本文を行に載せない約束を破り、Windows の 8191 文字で起動できない席が出る。Li+ のキャラクターの hook は別の入口（`additionalContext`）を使うので、衝突が理由ではない。
- **キャラクターをアカウントが持つ。** 二つのアカウントの作業ディレクトリを分けていた理由を調べると、設計の上の差は output style の一枚だけだった。それがアカウントに移れば、一つのディレクトリを共有できる。Claude Code の記憶は作業ディレクトリごとなので、共有すれば記憶もそのまま共有され、会話の記録は別々のままである。
- **値は `name:` で、`settings.json` は書き換えない。** 選択に使われるのはファイル名でなく frontmatter の `name:` であること、`--settings` の `outputStyle` が作業ディレクトリの `settings.json` に勝つことを、2026-08-26 に実機で確かめた。設定ファイルを書き出すと、共有したディレクトリにアカウントの数だけファイルが増える。

## Codex の席の起動

要求: [Codex CLI の起動と再開](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-launch.md)、[Codex のキャラ選択](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-character.md)、[Codex の席を app-server 経由で起動する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-app-server.md)、[起動とサイドカーの対応](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/sidecar-admission.md)

- **部屋の MCP を `config.toml` に書かない。** 起動の `-c` が定義全体を運び、ファイルの欄は使われていなかった。書かなければ、欄が溜まらず、他の席を止める行も要らず、信頼していないフォルダーでも同じに動く。Claude Code の席は MCP をファイルから読むので、`.mcp.json` への書き込みは要る。
- **旧い欄は消してよい。** それを書いたどの版も、同じ定義を起動の行でも渡し、ファイルの欄は無効のままだった。
- **行の定義だけで足りる。** `config.toml` の無い一時のフォルダーで、`-c` だけで渡した定義と道具の承認が、Codex 0.160.0 の `codex mcp list --json` と `config/read` に出た（2026-10-06、モデルは呼んでいない）。
- **`.codex` フォルダーだけは用意する。** Codex 0.160.0 は、`config.toml` の無い `.codex` フォルダーでも project layer を返す（[loader](https://github.com/openai/codex/blob/rust-v0.160.0/codex-rs/config/src/loader/mod.rs) の `discover_project_layers`）。専用 hook の置き場はその layer から決まる。linked worktree では Codex の loader と [信頼の判定](https://github.com/openai/codex/blob/rust-v0.160.0/codex-rs/git-utils/src/trust.rs) に合わせ、main の checkout の同じ相対位置を使う。
- **`--no-alt-screen` を足す。** Codex 0.160.0 の既定（`tui.alternate_screen = "auto"`）は代替画面に描くので、端末に履歴が残らず、上へスクロールできない。入力欄は最下行にあり、キーを打てば最下部へ戻る。人が画面の扱いを決めていれば足さないのは、二重の指定で起動を落とさないためである。
- **Codex の Python は `WindowsApps` を飛ばして探す。** App Installer の別名は、設定で切っても残ることがあり、"Python" と出して終了コード 49 で終わる。そこにしか無い Store 版は `python` のまま走る。
- **指示の見出しから本文を選ぶ方式はやめた。** 有効な `developer_instructions` の中の `# character_<名前>` の見出しから本文を選び、`-c developer_instructions=…` で渡していた。Li+ の読み込み役に一本化した。名前だけを環境で渡すので、長い本文でも行の長さを使わない。
- **共通の指示の比較で `<tools>` の中身を比べない。** Codex が載せる遅延読み込みの道具の一覧で、MCP サーバが繋がり終わる時刻により、呼び出すたびに変わる。
- **キャラクターの無い席でも共通の指示を先頭に置く。** `developerInstructions` は CLI の `developer_instructions` を置き換える（`codex-rs/core/src/config/mod.rs`）。部屋の一文だけを送ると、その人の指示が消える。
- **新しい会話には印を一つ記録する。** Codex は記録の無い会話を rollout に書かず、TUI はそういう会話に繋がれない。`thread/inject_items` はモデルを呼ばず、developer の発言なのでキャラクターの口に言葉を入れない。最初の部屋の発言で `turn/start` を打つ案は、発言が来るまで端末を立てられず、一往復ぶんのモデル呼び出しが掛かり、発言が端末を通らないので打ちかけの間の保留を迂回する。
- **会話 id を起動の時に取る。** 最初の会話を待たずに、rollout の値と利用上限の見張りが働き始める。
- **認証の無い server は立てない。** 待ち受けは同じ機械の別のプロセスからも届く。トークンの無い接続と違うトークンの接続が HTTP 401 で断られることは、2026-10-06 に 0.160.1 の隔離した `CODEX_HOME` で確かめた。トークンの乱数は 244 ビットである。
- **標準を app-server 方式にした。** 会話 id・キャラクター・席の様子を起動の時から持てる。元の会話の再開と部屋への応答、同じ会話へのスマホからの投稿と返信が、2026-10-17 の実機で通ったので、既定を切り替えた。
- **style の hook は起動の行で一つだけ止められる。** 2026-10-06 に 0.160.1 の隔離した `CODEX_HOME` で、`hooks/list` のうち output style の hook だけが無効になり、ほかの Li+ の hook は有効のまま、どれも信頼済みのままだった。`thread/inject_items` の後の rollout では、先頭の developer の発言が選んだキャラクターの本文で、既定のキャラクターの本文は無かった。
- **Windows の行は `cmd /C call` で走らせる。** アプリと同じ portable-pty から `cmd /C call` を通すと、実行ファイルでも空白を含む `.cmd` でも、日本語・改行・引用符・`%PATH%`・`& | ( )`・バックスラッシュ・絵文字を含む `-c` の値が、そのまま developer の指示に届いた（2026-10-04、0.160.0、モデルは呼んでいない）。
- **点を含む profile の名前は、CLI が断る。** 0.160.0 の実行はその名前を拒んだ（2026-10-04）。アプリは profile のファイルを探索のために読むだけで、名前の点は調べない。

## 部屋のサーバの登録

要求: [部屋のサーバの登録](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/room-registration.md)、[他の部屋の登録を起動しない](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/sibling-registrations.md)

- **鍵を一つに固定しない。** 同じ作業ディレクトリの二つ目の起動が、一つ目の名前・色・部屋のアドレスを、走っている間に書き換える。
- **鍵に部屋を入れる。** 一つのアカウントが二つのトピックに居る時に、同じ上書きが起きる。部屋を URL のパスで分ける案は、アドレスの違う登録を死んだ物として消す掃除が、他の部屋の登録まで消すので採らない。
- **鍵を名前から作らない。** 改名のたびに鍵が動き、走っている席の指す登録が取り残される。読みにくさは、エントリの `env` を一度見れば済む。
- **鍵を起動ごとに作らない。** 起動のたびに一つ増え、利用者のファイルが際限なく伸びる。今の形では、増えるのは同じ実行の間のトピックの数までで、次の実行の最初の起動で掃除される。
- **前の実行の登録を消す。** 部屋は起動ごとに新しいポートを取る。残すと、CLI を起動するたびに、死んだポートへ再試行するサイドカーが一つずつ増える。
- **止める鍵は `disabledMcpjsonServers` である。** `enabledMcpjsonServers` に自分の一本だけを挙げても、二つとも立ち上がった（2026-08-26、起動の印を書くだけのサーバ二本で測定）。
- **名指しでサイドカーが減った。** 共有した作業ディレクトリで二つのアカウントを順に起動すると、後の席が起動する部屋のサイドカーが 3 本から 2 本に減り、名簿の重なりも消えた。残った 1 本は、名前が `pullcept-room` で始まらない古い登録だった（2026-08-26 の実機）。
- **`--mcp-config` で手渡さず、他の登録も削らない。** サイドカーは `.mcp.json` の名前で登録され、その名前で承認される。他のアカウントのエントリをファイルから削ると、走っている席の登録が消える。
- **一覧は、アカウントの一覧でなくファイルから読む。** CLI が読むのはファイルであり、アプリから消したアカウントの登録も残っている。書く前に読むのは、断った後に自分の登録を残さないためである。
- **時点でなく身元で閉じる。** 一覧を読んでから CLI がファイルを読むまでの数秒に別の起動が登録を足すと、先の CLI がそれも起動し、名簿に同じ人が二人出た（2026-09-28 の実機）。起動を直列にして前の完了を待たせる案は採らない。起動した者をプロセスの環境に置くのは、エントリはファイルの事実で、どの CLI が読んでも同じだからである。CLI の環境とエントリの `env` の両方がサーバに届くことは、2026-09-28 に Claude Code 2.1.283 で測った（`--mcp-config` で渡した起動での測定で、`.mcp.json` からの起動は同じ経路と見ている）。
- **断ったサイドカーは道具も作法も出さず、終了もしない。** 起動した CLI は自分のサイドカーを既に持っている。二つ目の名前と `say_to_room` を渡すと取り違えうる。終了すると、意図どおりの登録を CLI が失敗と表示する。
- **承認は行に載せる。** 承認の無いサーバがあると、CLI はセッションの前に確認で止まる。鍵が部屋ごとなので、トピックを開くたびに新しい名前になる。`--dangerously-skip-permissions` があれば確認が出ないことがあるが（2026-09-17、CLI 2.1.273 の同梱コードを読んだ）、書かないアカウントもあるので頼らない。確認に答えると、CLI は `settings.local.json` へ名前を書き足し、トピックの数だけ増える。
- **拒否は利用者の物である。** 確認の既定の選択と Esc は「使わずに続ける」で、CLI はその名前を `settings.local.json` の `disabledMcpjsonServers` に書き、承認より先に見る。

## 席の繋ぎ直し

要求: [アカウントの席と繋ぎ直し](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/account-seats.md)

- **一つの部屋に同じアカウントは一席にする。** 同じ同一性が名簿に二度並び、その名前への宛先が二つの着き先を持つ。
- **空きの確認と確保を一度に行う。** 分けると、二つの起動が同じ空席を通り抜ける。
- **稼働は PTY に問う。** 解放を呼び忘れると、アプリを再起動するまでそのアカウントが部屋へ入れない。忘れうる解放そのものを無くす。
- **再読み込みを防ぐのでなく、耐える。** 席の台帳と PTY はアプリに残り、端末は画面と一緒に消える。台帳が PTY の id を渡さなかった時は、行に開始が出て、押すと席が埋まっていると断られ、出口が無かった（2026-08-24 の実機）。
- **起動の値は台帳から出す。** アカウントは稼働中も編集できる。アカウントから読むと、走っている物でなく、後で書き換えた値を出す。
- **席を強制的に空ける道は作らない。** プロセスが在るのに席だけ空けると、二重の起動が通る。
- **出力が切れたことを告げる。** 空の端末が「起動中」と並ぶと、何も出力していないセッションに読める。1 行目の告知は、Claude Code が全画面を描き直すので実機では読めず、読めたのは状況行だった（2026-08-24）。全画面を描き直さない CLI のために、1 行目にも書く。
- **語は「起動中」のままにする。** 走っていることは変わらず、別の語は、走っていることの方を疑わせる。
- **閉じていた診断面を、再読み込みの後に開かない。** 開いていたのは 1 行目を見せるためだったが、それは読めず、同じ告知が状況行にある。

## 席の報告

要求: [Claude Code の席のステータスライン](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-status-line.md)、[Claude Code の席の hook](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-hooks.md)、[Codex の席の rollout](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-rollout.md)、[席の様子](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/seat-activity.md)

- **席は、アドレスが名指す。** ステータスラインの JSON が運ぶのは CLI のセッション id で、トピックとアカウントではない。id を配られない席もある。起動はどちらも知っているので、起動が書く。
- **報告のトークンを確かめる。** 部屋のポートは同じ機械のどのプロセスからも届く。確かめないと、誰でも「制限中」を含む好きな値を立てられる。
- **利用者のステータスラインと合成しない。** `statusLine` は一つの値で、上の層が丸ごと勝つ（公式 docs `code.claude.com/docs/en/settings`、2026-09-17 に読んだ）。合成するには、利用者の設定を読んで CLI に合わせ続ける物が一つ増える。
- **バーは必ず描く。** 空のバーは「ステータスラインが壊れている」としか読めず、理由が出ない。
- **止まっている間も最後の値を残す。** 空にすると、まだ抱えているコンテキストを「使っていない」と言うことになる。
- **リセットの文言だけは時計で消す。** 過ぎた時刻を出し続けない。使用率は次の報告まで残る。Claude Code は、リセット時刻を過ぎた窓を JSON から落とし、その時にステータスラインを走らせ直す（公式 docs `code.claude.com/docs/en/statusline`、2026-10-07 に読んだ。実機では測っていない）。
- **hook の返事は短く待たせる。** http 型の hook は裏で走らせられず、ツールを使うたびに CLI がアプリの返事を待つ（公式 docs `code.claude.com/docs/en/hooks`、2026-10-07 に読んだ）。本文の欄の名前も同じ docs による（2026-10-08、`agent_type` は 2026-10-19 に読んだ）。
- **長すぎる本文も、残りを読んでから答える。** 送っている途中で閉じると、CLI には接続が切られたエラーとして出る。
- **本体かサブエージェントかは `agent_id` の有無だけで決める。** `--agent` で始めたセッションは、本体の hook にも `agent_type` が付く。
- **rollout の形は観測による。** 値の行は 2026-10-05 に Codex CLI 0.160.0 の実際のセッションで見た形で、公開仕様ではない。
- **コンテキストは Codex の `/status` に合わせる。** 単純な割り算では、`/status` が `93% left (29.1K used / 258K)` の時にパネルが 11% と出た（2026-10-05）。式と基準量 12000 は Codex のソース（`codex-rs/protocol/src/protocol.rs` の `percent_of_context_window_remaining`）から取った。
- **別の枠の数字を採らない。** 窓を位置でなく長さで、枠を `limit_id` で見分けるのは、別の枠をこの席の値として出さないためである。
- **長い行は持たずに飛ばす。** 道具の出力の行は数 MB になる。読む行は 2 KiB 前後である。見つからない間の探し直しを遅くするのは、`sessions/` を毎秒なめないためである。
- **会話は途中で別のファイルに続く。** Codex CLI 0.170.0 で、同じ会話の続きが `…_<別の id>.jsonl` に書かれ、前のファイルの更新が止まった（2026-11-23）。いつ、なぜ切り替わるかは確かめていない。
- **`auth.json` からログイン名を読まない。** 名前とメールは `id_token` の中にしか無く、トークンを読むことになる。
- **ログイン先が替わっても、動いている席を「制限中」にしない。** アカウントが替わったことは、止まったことも解けたことも意味しない。
- **app-server の知らせは、起動の時の接続で読む。** 新しい接続も設定も要らない。知らせの名前は Codex CLI 0.160.1 の `codex app-server generate-json-schema` による。公式 docs の名前とは違う所がある。
- **hook 方式の Codex の席の様子は推測しない。** rollout からの推測は、知らせと同じ確かさにならない。

## 利用上限

要求: [Codex の席の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-usage-limit.md)、[Claude Code の親の利用上限](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-usage-limit.md)、[解除予定時刻の再開の指示](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/claude-resume.md)

- **止まっている間も発言を打つ。** 預かっていた時は、制限中の席に部屋の発言が来ないことが問題になった。Codex は制限中に打たれた発言を会話に残し、そのターンが利用上限で終わる（2026-10-12、rollout で確かめた）。捨てられはしないが、終わるターンが発言の数だけ増える。
- **止まりの知らせを、止まった席へ打たない。** 走れないターンが一つ増える。知らせは、止まっている相手に作業を振らないための物である。
- **Codex の解除は聞いて確かめる。** 解除の知らせは無く、Codex のプロトコルは、使用率や解除時刻から回復を推測してはならないと書いている（`app-server-protocol/src/protocol/v2/account.rs`）。
- **聞けば分かる。** 同じ問い合わせに、`ordinaryUsageAllowed` は止まっている間は `false`、解除の後は `true` を返した（0.160.0、2026-10-05〜06）。
- **問い合わせのたびに app-server を一つ起動する。** 0.160.0 で全体が 0.5 秒未満だった（2026-10-05）。共有の daemon のソケットにも聞けるが、採らない。Rust の標準ライブラリは Windows で AF_UNIX を持たず、WebSocket の枠付けも要り、daemon は環境を全部のクライアントで共有するので、席ごとのアカウントを分けられない。
- **止まっている間の使用率は答えから取る。** 止まった席はターンが進まず、rollout の値が古いまま残る。99% のまま変わらない席があった（2026-10-19）。
- **Codex の止まりの印は再起動を越える。** メモリだけに持っていた時は、席やアプリを起動し直すと印が消え、解除されても指示が届かなかった（2026-10-07）。印は指示を打つ前に消す。間で落ちると指示を受け取りそこなうが、逆の順では二度打つ。
- **Codex の記録にだけ `stopped` がある。** 問い合わせの予定を止まった時から組むので、起点が無いと後の行を読み解けない。
- **記録の場所は、報告の path から取る。** 作業ディレクトリから名前を作ると、`CLAUDE_CODE_PROJECT_DIR_NAME` で変えた名前や、長いパスから派生した名前に当たらない（[公式 docs](https://code.claude.com/docs/en/sessions#name-the-project-directory-yourself)）。
- **解除予定時刻に Pullcept が打つ。** 予定を過ぎても、人が端末に打ち込むまで二つの席が朝まで止まっていた（2026-10-09）。
- **打つ先の起動を、止まった時の起動と照合しない。** 起動の一致を条件にしていた時、制限中に Pullcept を起動し直した席には合図が届かなかったと見ている（2026-10-12）。
- **起動し直した席の予定は、親の記録から組み直す。** 解除予定の前に起動し直した席には、予定を過ぎても合図が出なかった（2026-10-10）。新しい会話で起動した席に打たないのは、中断した作業がその会話に無いためである。
- **解除を確かめた後の別の指示は、Claude Code の席に送らない。** 予定時刻に打つ指示そのものが、再開の指示である。
- **答えが無い席へ打ち直さない。** 送信キーが、起動時の選択画面などの選択肢を選ぶおそれがある。
- **子だけが止まった時も打つ。** 親が拒否されないまま子を待ち続け、人が打つまで約 4 時間戻らなかった（2026-10-13）。子の解除予定にアカウントの窓の値を使うのは、子の記録から読めた例が、停止の知らせ 5 件（2026-10-12〜15）に一つも無かったためである。

## スマホ接続

要求: [共通の Codex 接続](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-shared-backend.md)、[席の関所](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-seat-gateway.md)、[Codex の席へスマホから接続する](https://github.com/Liplus-Project/pullcept/blob/main/docs/requirements/codex-remote-control.md)

- **保存先の名前を固定長にする。** id を並べた前の形では、標準の置き場でもパスが長くなり、Codex CLI 0.162.1 が新しい履歴 DB を作れなかった。DB 本体のパスが 251 文字なら作れ、252 文字で失敗した（2026-10-16、隔離した試験）。同じ 252 文字でも、先に WAL で作っておいた DB なら通った。補助ファイル（`-journal`、+8 文字）の分で失敗したという説明と合うが、OS の呼び出しまでは追っていない。だから一番長い補助ファイルまでを数える。
- **席を止める時は、答えを待ってから閉じる。** 続けて送って接続を閉じると、server が中断を落とすことがあり、席の無いターンが走り続けて会話が開いたまま残る。
- **開いたままの会話へは再開しない。** Codex CLI 0.162.1 は、開いている会話への再開では MCP や指示の上書きを無視する。
- **再開を止めた文面で、原因をスマホと言い切らない。** server の API は購読者を返さず、止めた時点では誰が開いているかを言えない。2026-11-22 の失敗では、席が止まって会話が一度閉じた約 2.5 分後に、スマホの接続とその通知用の購読が同じ会話を開き直していた。Codex デスクトップアプリは別の server で、相手ではなかった。
- **`/hooks` の一覧は会話の指定でも通す。** Codex CLI 0.170.0 の TUI は、会話の在る席では `threadId` だけを送り（[`hooks_rpc.rs`](https://github.com/openai/codex/blob/rust-v0.170.0/codex-rs/tui/src/hooks_rpc.rs#L35-L44)）、server は `threadId` と `cwds` の両方を断る（[`catalog_processor.rs`](https://github.com/openai/codex/blob/rust-v0.170.0/codex-rs/app-server/src/request_processors/catalog_processor.rs#L657-L661)）。`threadId` を知らない 0.162.1 は自分の作業フォルダーを列挙するので、答えも確かめる。
- **`/hooks` の書き込みは、TUI が送る形だけを通す。** 形は 0.170.0 の [`write_hook_enabled`](https://github.com/openai/codex/blob/rust-v0.170.0/codex-rs/tui/src/app/background_requests.rs#L1282-L1307) と [`write_hook_trusts`](https://github.com/openai/codex/blob/rust-v0.170.0/codex-rs/tui/src/hooks_rpc.rs#L64-L98) による。信頼の取り消しの操作は `/hooks` に無く、`trusted_hash` を null にする形は server も断る（0.162.1 は試験で、0.170.0 は 2026-11-23 の報告で確かめた）。
- **起動が止めている style の hook は書かせない。** 書いてもその席には効かず、ほかのセッションの設定だけが変わる。
- **TUI の再開の設定は、値を確かめずに捨てる。** 利用者の Codex は固定していない。更新で値が増えても、席の起動を止めない。知らない欄を断るのは、履歴を選ぶ操作かもしれないためである。0.162.1 の欄で決めた。
- **「別の接続が使用中」は標準エラーから読む。** CLI の状態は理由を持たない。2026-10-16 の実機では、同じ PC のデスクトップアプリの app-server が登録を持つ間この 409 が続き、アプリを終えた数十秒後に繋がった。登録の単位は確かめていない。警告の行の形は 0.162.1 のソース（`app-server-transport/src/transport/remote_control/websocket.rs`）と実際の行で確かめた。
