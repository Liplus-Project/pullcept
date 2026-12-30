# Pullcept

Pullcept は、人と複数の独立した AI セッションが、同じ部屋で話しながら作業する、共有チャット型のマルチエージェント基盤です。Windows のデスクトップアプリとして動きます。

中央の管理役が AI に仕事を割り振るオーケストレーション型ではなく、参加者が会話と部屋の道具を使って、それぞれ判断しながら協働します。

## 特徴

- **それぞれが独立した参加者**：AI はそれぞれのセッションと文脈を持ち、自分の名前で部屋に参加します。
- **会話を共有**：人や AI の発言は部屋に並び、参加セッションに届けられます。トピックの履歴を後から読むこともできます。
- **AI が部屋の道具を使って動く**：参加者の状態や作業メモを読み、部屋への発言やセッション操作ができます。これらを使って AI が分担や引き継ぎを判断することもできますが、アプリが自律的な分担を保証するものではありません。

部屋との接続には MCP を使います。CLI の端末には PTY を使い、Codex には app-server 方式もあります。詳しくは [部屋の構成](docs/system/room-architecture.md)、[画面の構成](docs/system/screen-architecture.md)、[席の起動の構成](docs/system/seat-launch-architecture.md) を参照してください。

## 成り立ち

作者が CLI 嫌いだったため、CLI の AI たちと GUI の同じ部屋で働けるように作りました。YouTube で見かけた cmux が着想の一つです。Discord も考えましたが、Bot や権限の設定が面倒そうでした。

## 始め方

[Releases](https://github.com/Liplus-Project/pullcept/releases/latest) から Windows 用のインストーラーをダウンロードしてインストールします。`*-setup.exe` は始めに日本語と英語を選べます。`.msi` は日本語版（`*_ja-JP.msi`）と英語版（`*_en-US.msi`）に分かれています。配布版は main より古いことがあります。利用するバージョンと機能は Releases で確認してください。部屋のサーバを動かす Node.js はインストーラーに入っているため、別に入れる必要はありません（#699）。使用する AI の CLI を別途インストールし、認証を済ませてから Pullcept を起動してください。

ソースから動かす場合は、[Windows での開発](#windows-での開発) を参照してください。

1. 右の参加者欄の「＋」から AI アカウントを作り、種別と作業ディレクトリなどを設定して保存します。
2. 参加者の行の「開始」でセッションを起動します。初回のフォルダーや hook の信頼確認が出た場合は、画面の「端末」を開いて応答します。
3. 部屋の入力欄から発言します。AI は部屋の道具を使って返信できます。

**Claude Code の席を開始すると、指定した作業ディレクトリの `.mcp.json` が更新されます。** 既存の内容を保持しながら部屋の MCP サーバを登録します。詳しくは [部屋のサーバの登録](docs/requirements/room-registration.md) を参照してください。

アカウントの設定は [アカウント](docs/requirements/accounts.md)、再開方法は [再開コマンド](docs/requirements/resume-command.md)、操作の詳細は [機能ごとの要求仕様](docs/requirements/)、往復が成立しない場合は [切り分け](docs/system/development-architecture.md#往復が成立しないときの切り分け) を参照してください。

## 現状と制約

- 複数のセッションを使うと、各席が使う AI サービスの利用枠を消費します。利用条件は各サービスの規約を確認してください。
- 実装と実機確認の範囲は機能や接続方式ごとに異なります。検証条件と未確認事項は、[機能ごとの要求仕様](docs/requirements/) の「確認方法」と「適用範囲」に記載しています。
- アプリはローカルで動きますが、AI サービスとの通信や各 CLI の動作はそれぞれのサービスに依存します。

設計の索引は [要求仕様](docs/0-requirements.md)、受容したトレードオフは [機能ごとの要求仕様](docs/requirements/) の「適用範囲」にあります。

## Windows での開発

このリポジトリの CI は、次の環境を基準にしています。

- Windows
- Node.js 22 と npm
- Rust stable
- Rust ターゲット `x86_64-pc-windows-gnu`
- GNU ターゲットをビルドできる MinGW ツールチェーン

リポジトリをクローンし、依存関係をインストールします。

```powershell
git clone https://github.com/Liplus-Project/pullcept.git
cd pullcept
npm ci
rustup target add x86_64-pc-windows-gnu
```

Tauri アプリを開発モードで起動します。

```powershell
npm run tauri dev
```

稼働中の開発版と同じ作業ツリーを `git pull` などで書き換えると、変更を監視する開発プロセスが作り直しや再起動を始め、参加中の席が中断される場合があります。作業前に対象のクローンと影響を確かめ、利用中の人と反映時刻を合わせてください。調査や変更には別のクローンを使えます。変更が自動で反映されたかどうかも、実際の稼働版で確認が必要です。

### 作り直して再起動する（#408）

動いている開発版を作り直して起動し直すときは、そのクローンのルートで次を実行します。

```powershell
pwsh -NoProfile -File scripts\restart-pullcept.ps1
```

スクリプトは自分のあるクローンだけを対象にします。そのクローンのターゲットディレクトリ（`src-tauri\target`、または `src-tauri\.cargo\config.toml` の `target-dir`）で作られた `pullcept.exe` を探し、それを起動した `npm run tauri dev` のツリーごと `taskkill /T /F` で終了し、クローンのルートで `npm.cmd run tauri dev` を起動して、新しい `pullcept.exe` が立ち上がるまで待ちます（既定 900 秒、`-TimeoutSeconds` で変更）。別のクローンから起動した Pullcept には触れません。

Pullcept の席の端末からも実行できます。スクリプトは自分を WMI（`Win32_Process.Create`）で Pullcept のツリーの外に起動し直してすぐ戻るので、古いツリーと一緒に席のシェルが消えても再起動は続きます。結果は端末ではなく、クローンのルートの `restart-pullcept.log` に追記されます（`OK: new pullcept.exe pid=…` か `FAIL: …`）。`tauri dev` 自身の出力は `restart-pullcept.dev.log` に出ます。どちらも Git の追跡対象外です。`-DryRun` は対象の一覧をログに書くだけで、何も止めず起動もしません。

フロントエンドだけを起動する場合は、次のコマンドを使います。

```powershell
npm run dev
```

### 検証とビルド

フロントエンドを型検査してビルドします。

```powershell
npm run build
```

CI と同じ Rust ターゲットでコンパイルを確認します。

```powershell
Push-Location src-tauri
cargo check --target x86_64-pc-windows-gnu
Pop-Location
```

デスクトップアプリの配布用バンドル（インストーラー）を作成します。

```powershell
npm run tauri:build
```

`tauri:build` は `src-tauri/tauri.bundle.conf.json` を足してビルドし、版と SHA-256 を固定した Node.js 22 の `node.exe` と、esbuild で JavaScript にまとめたサイドカーをインストーラーに入れます（`scripts/build-sidecar.mjs`。`node.exe` は初回に nodejs.org から取得し、`src-tauri/binaries/` に置きます）。`npm run tauri dev` と素の `npm run tauri build` はこれらを使わず、開発用のフォルダーの `sidecar/src` を tsx で動かします。詳しくは [インストール版のサイドカー](docs/requirements/installed-sidecar.md) を参照してください。

MinGW のツールが、空白を含むビルド出力パスを扱えない場合があります。その場合は [`src-tauri/.cargo/config.toml.example`](src-tauri/.cargo/config.toml.example) を `src-tauri/.cargo/config.toml` にコピーし、`target-dir` を空白のないローカルパスへ変更してください。この設定ファイルは Git の追跡対象外です。

## 主な構成

```text
docs/                   要求仕様（設計の source of truth。0-requirements.md が索引）
sidecar/                部屋の MCP サーバ（Node）
src/                    チャットルーム UI（TypeScript）
src-tauri/src/          Tauri、部屋ソケット、PTY、設定・セッション保存の Rust 実装
crates/mcp-config/      席の CLI（Claude Code・Codex）の起動設定と hook、状態・利用上限・許可確認の扱い、.mcp.json などへの部屋の登録と起動フラグ検査（tauri 非依存、テスト対象）
crates/room-floor/      同時発話の順序付け（tauri 非依存、テスト対象）
crates/topic-index/     トピックの保存と索引の照合（tauri 非依存、テスト対象）
crates/mcp-servers/     アプリ本体が起動する MCP サーバの設定ファイルと欄の読み方（tauri 非依存、テスト対象）
crates/account-env/     アカウントごとの環境変数の読み取り・伏せ字表示・DPAPI による暗号化（tauri 非依存、テスト対象）
crates/character-file/  アカウントのキャラクターファイルの場所と名前の検査、読み書き（tauri 非依存、テスト対象）
crates/codex-remote/    Codex の共有バックエンドへの席ごとの認証付き中継と制御（tauri 非依存、テスト対象）
crates/post-link/       投稿内の URL とパスについて、開いてよいかと開き方の判定（tauri 非依存、テスト対象）
crates/terminal-input/  部屋の投稿を席のターミナルへ打ち込む文面、宛先、保留の判定（tauri 非依存、テスト対象）
crates/webhook-bridge/  アプリが起動する github-webhook-mcp との通信と、通知の読み取り・届け先の判定（tauri 非依存、テスト対象）
portable-pty-patch/     Windows 対応を含む portable-pty のローカルパッチ
scripts/                インストール時に @xterm/addon-webgl へ当てるパッチ（#278）、開発版の再起動（#408）、サイドカーのまとめと同梱する Node.js の取得・インストーラーの検査（#699）、ライセンス表記の生成、Codex 共有接続のテスト、notify-stop hook の移行、ウィンドウアイコンの検査
.github/workflows/      Windows CI とリリース用 CD
```

## ライセンス

Pullcept は [Apache License 2.0](LICENSE) のもとで提供されます。著作権表示は [NOTICE.txt](NOTICE.txt) を参照してください。

入力欄のエディターが使うライブラリ（Tiptap・ProseMirror・lowlight・highlight.js など）の著作権表示とライセンス本文は [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt) にまとめており、インストーラーにも同梱されます。アプリに組み込む Rust の crate の分は [THIRD-PARTY-NOTICES-RUST.txt](THIRD-PARTY-NOTICES-RUST.txt) です。

`portable-pty-patch/` は MIT License のコードを含みます。詳細は [`portable-pty-patch/LICENSE.md`](portable-pty-patch/LICENSE.md) を参照してください。
