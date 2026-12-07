# Hatebu Reader

はてなブックマークの人気・新着エントリーを読むための、Windows・macOS 向けデスクトップアプリです。総合と 8 カテゴリの一覧から記事を開き、記事とはてなブックマークのコメントを同じ画面で切り替えて読めます。広告やメニューを除いて本文だけを読むリーダー表示や、キーボードだけでの操作にも対応しています。

株式会社はてなとは関係のない非公式のアプリです。開発者は [diffshare](https://github.com/diffshare) です。不具合や要望は [Issues](https://github.com/diffshare/HatebuReader/issues) にお寄せください。

![Hatebu Reader の画面。左にカテゴリ、中央にエントリーの一覧、右にリーダー表示の記事（記事の内容はぼかしています）](docs/images/screenshot.png)

## 入手

[Releases](https://github.com/diffshare/HatebuReader/releases) で、Windows（x64）と macOS（Apple Silicon）向けの ZIP を配布しています。ZIP を展開してから起動してください。v0.1.0 から移行するときは、新しい ZIP を手動でダウンロードし、Windows は別のフォルダーへ展開、macOS はアプリを置き換えてください。

初回の起動時は OS の警告が出ることがあります。

- Windows：展開したフォルダー直下の `HatebuReader.exe` を開きます。「Windows によって PC が保護されました」と出たら、「詳細情報」から「実行」を選びます。
- macOS：`Hatebu Reader.app` を「アプリケーション」に移して開き、開けないと表示されたら「システム設定」の「プライバシーとセキュリティ」で「このまま開く」を選びます。

起動後に新しい安定版を自動で確認します。すぐに確認するには、左のカテゴリ欄の「更新を確認」を押します。新版が見つかったら、Windows は「再起動して更新」を押し、macOS は表示された更新画面からインストールします。

## キーボード操作

| キー | 動作 |
|---|---|
| `j` / `k` | 一覧の選択を次・前の行へ移す |
| `Enter` | 一覧で選択した記事を開く |
| `Space` / `Shift`+`Space` | 記事を 1 画面分下・上へスクロール |
| `1`〜`9` | カテゴリを選ぶ（総合 = 1 … アニメとゲーム = 9） |
| `h` / `l` | 前後のカテゴリ |
| `t` | 人気と新着の切替 |
| `c` | 記事とコメントの切替 |
| `o` | 表示中のページをブラウザで開く |
| `r` | リーダー表示の切替 |
| `Shift`+`r` | 一覧を再読み込み |
| `Esc` | 記事ページから一覧へキー操作を戻す |

記事ページをクリックするとキー入力はページ側へ渡ります。一覧に戻すには `Esc` を押すか、一覧をクリックします。

ビルド方法や仕組みは [docs/development.md](docs/development.md) を参照してください。

## ライセンス

MIT License です（[LICENSE](LICENSE)）。同梱している Readability.js は Apache License 2.0 です（[assets/readability/LICENSE.md](assets/readability/LICENSE.md)）。配布 ZIP には依存ライブラリのライセンス一覧（`THIRD-PARTY-LICENSES.html`）が入っています。Windows 版では `current/` 内にあります。macOS 版では `Sparkle-LICENSE.txt` も同梱します。
