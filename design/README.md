# design

UI 設計キャンバスの元ファイル。公開先は `docs/system/screen-architecture.md` の「設計キャンバス」節にリンクがある。

- `Main.dc.html` — 今の画面（実装をそのまま描いたもの）
- `Vision.dc.html` — 当時の構想（2026-08-21）。今の実装はこれを追い越している
- `canvas.json` — 2 枚の配置、付箋、開く位置

`Main.dc.html` の色と寸法は `src/styles/base.css` の実値（ライト）をそのまま使っている。実装側のトークンを変えたら、こちらも合わせること。`Vision.dc.html` は当時の構想であり、2026-08-21 の値のままである。

公開版は Claude Code の `/design` で作ったキャンバス（`docs/system/screen-architecture.md` のリンク先）であり、元ファイルを直したらその `project/` に同じ中身を出し直す。`pullcept-ui.html`（約 2.2MB、エディタ本体を含む）は生成物なので追跡しない。

キャンバス側で編集された場合は、先に公開版を読み戻してからこちらを直す。手元の古い版で上書きしないため。
