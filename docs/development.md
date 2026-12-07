# 開発者向けの説明

## ソースからビルド

必要なもの：

- Rust stable（edition 2024 に対応したもの）
- Windows：Visual Studio 2022 の C++ ビルドツールと Windows SDK、Microsoft Edge WebView2 Runtime（Windows 11 には標準で入っています）
- macOS：Xcode Command Line Tools（Xcode 本体は不要）
- GPUI は GPU を使用するため、対応する GPU とドライバー

リポジトリのフォルダーで次のコマンドを実行します。

```sh
cargo run --locked --release
```

macOS では GPUI の `runtime_shaders` 機能を有効にし、Metal シェーダーを起動時にコンパイルします。そのため Xcode 本体がなくてもビルドできます。

Windows のリリース版は GUI アプリとして作るため、起動時にコンソールウィンドウを開きません。デバッグ版はエラーなどの出力を見られるよう、コンソールアプリのままです。

## 仕様

ログイン不要の公開 RSS を使用します。ブックマークの追加・編集、記事のオフライン保存は実装していません。件数と並び順は RSS の配信内容に従います。既読・カテゴリの選択・リーダー表示の設定は保存せず、起動のたびに「総合・人気」の通常表示から始まります。

### RSS の取得

はてなの[過剰アクセスに関する注意事項](https://b.hatena.ne.jp/help/entry/notice_access)に従い、同じ RSS フィードを取得してから 30 分以内は、カテゴリや人気・新着を切り替えても取得し直さず、前回の一覧を表示します。最新の一覧が必要なときは `Shift`+`r` か一覧の再読み込みボタンで取得します。

### 記事の表示

一覧の記事をクリックするか、`j` / `k` で行を選んで `Enter` を押すと、アプリ内にサイト本来のページを読み込みます。Windows は WebView2、macOS は WKWebView を使います。一覧の選択を移動したりカテゴリを切り替えたりしても、表示中の記事は維持します。ページ内の別ウィンドウ向けリンクは同じ WebView に開きます。ダウンロードは「ブラウザで開く」から行ってください。

各ページには、`Esc` を一覧へ通知するための短いスクリプトを読み込み時に追加します。通知を受けたアプリは、キー入力の行き先を一覧へ戻す以外の処理をしません。

Windows では WebView の Cookie・キャッシュを `%LOCALAPPDATA%\hatebu-reader\WebView2` に保存します。既定のブラウザーとは別のプロファイルです。macOS では WKWebView の既定の保存先を使います。初期化に失敗した場合はエラーを表示し、記事側の「再読み込み」で再試行できます。

GPUI 0.2.2 の DirectComposition は子ウィンドウより手前に描画されるため、Windows では起動時に `GPUI_DISABLE_DIRECT_COMPOSITION=1` をプロセス内で設定し、HWND swapchain を使用します。

### リーダー表示

ツールバーの本のアイコンか `r` で切り替えます。ページの読み込みが終わると、Mozilla の [Readability.js](https://github.com/mozilla/readability)（0.6.0、`assets/readability/`）で表示中のページから本文を取り出し、サイト名・読む時間の目安・タイトル・本文だけの表示に置き換えます。そのため、読み込み中は元のページが一瞬見えます。オフにするとページを読み込み直します。

- オンのまま別の記事を開くと、その記事もリーダー表示にします。
- 本文を取り出せないページ（本文が 200 文字未満など）は元のページのまま、帯で知らせます。次のページでは再び試します。
- はてなのコメント一覧では使えません。
- ページの CSP で止められないよう、スタイルは `<style>` を挿入せず CSSOM（`adoptedStyleSheets`）で当てます。

## テストと検査

```sh
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo run --locked -- --check-feeds
```

`--check-feeds` はウィンドウを開かず、全 18 フィードを 1 回ずつ取得して解析します。ネットワーク接続が必要です。取得失敗時は終了コード 1 を返します。デバッグ版で実行してください（Windows のリリース版は GUI アプリのため、結果が表示されません）。

GPUI と WebView2 の実イベントループを使用する統合テストは、Windows で次のコマンドで実行します。ローカルの HTTP テストページを使用し、記事読み込み・JavaScript 実行・戻る・進む・再読み込み・表示領域の変更・リーダー表示（CSP 付きのページでの適用と、抽出できないページの通知）を検証します。ウィンドウを開くため、通常のテストからは除外しています。macOS の GPUI はメインスレッドでの起動を求めるため、`cargo test` からは実行できず対象外です。

```sh
cargo test --locked webview_runtime -- --ignored --test-threads=1
```

## CI とリリース

- `.github/workflows/ci.yml`：PR と main への push で、Windows と macOS の書式チェック・clippy・テスト・ビルドを行います。WebView2 の統合テストは Windows で試行し、失敗しても全体は止めません。`actions.lock` の検証も行います。
- `.github/workflows/release.yml`：`v` で始まるタグを push すると、両 OS の ZIP と Windows 更新用のファイルを 1 件の Release 下書きに添付します。タグは `Cargo.toml` の `version` と一致させます。配布の設定を変える PR と手動実行では、テスト用公開鍵でビルドし、同じ形式のファイルを Actions の成果物に保存します。
- 依存ライブラリのライセンス一覧は [cargo-about](https://github.com/EmbarkStudios/cargo-about) で作ります（`about.toml`、`about.hbs`）。`about.toml` で許可していないライセンスの依存が入ると失敗します。
- 外部の Action は GitHub の[ワークフローのロックファイル](https://docs.github.com/en/actions/concepts/security/workflow-dependency-lockfiles)（`.github/workflows/actions.lock`）で固定します。ワークフローの `uses:` を変えたら `gh actions-lock` で作り直します。更新は Dependabot が PR で知らせます。
- main は ruleset で保護しています。変更はブランチと PR で入れ、`check (windows-latest)` と `check (macos-latest)` が通る必要があります。

### 更新用の公開鍵を設定する

Windows の更新には Velopack 1.2.161 と [minisign 2.0.0](https://github.com/jedisct1/minisign/releases/tag/2.0.0) を使用します。署名作業を行う端末で、Ed25519 の鍵を生成してパスワードを設定します。`update.pub` の 2 行目を GitHub Actions のリポジトリ変数 `HATEBUREADER_WINDOWS_UPDATE_PUBLIC_KEY` に登録します。

```sh
minisign -G -E -p update.pub -s update.key
```

macOS は [Sparkle 2.9.6](https://github.com/sparkle-project/Sparkle/releases/tag/2.9.6) を同梱します。Sparkle の配布アーカイブを展開し、`bin/generate_keys --account hatebureader` を実行します。表示された公開鍵の Base64 1 行をリポジトリ変数 `HATEBUREADER_MACOS_UPDATE_PUBLIC_KEY` に登録します。配布時にその値を `.app` の `Info.plist` の `SUPublicEDKey` に書き込みます。

秘密鍵は署名端末に保管し、バックアップします。GitHub Actions には公開鍵だけを渡します。

### 配布物を署名して公開する

1. バージョンに対応するタグを push します。Release 下書きに Windows と macOS の ZIP、`diffshare.HatebuReader-<version>-full.nupkg`、`releases.win.json` がそろったことを確かめます。
2. 下書きから `releases.win.json` と macOS の ZIP を空の作業ディレクトリにダウンロードします。対象タグの成功した Actions 実行から取得した成果物と、両ファイルの SHA-256 を照合します。`releases.win.json` はバイト列を変えずに署名します。Sparkle は `generate_appcast` で ZIP に署名して `appcast.xml` に署名を埋め込み、`appcast.xml` 自体にも署名します。
3. 下のコマンドで署名と macOS ZIP の URL を検証します。`releases.win.json.minisig` と `appcast.xml` を同じ下書きへ添付します。
4. 両 OS で後述の実機確認を済ませ、下書きの 6 ファイルを 1 件の最新版 Release として同時に公開します。

```sh
set -eu
repo=diffshare/HatebuReader
tag=v0.1.1 # 対象のタグに置き換える
sparkle_bin=/path/to/Sparkle-2.9.6/bin
minisign_keys=/path/to/windows-signing-keys
work=$(mktemp -d)
gh release download "$tag" --repo "$repo" --dir "$work" \
  --pattern releases.win.json --pattern "HatebuReader-$tag-macos-arm64.zip"
cd "$work"

minisign -S -s "$minisign_keys/update.key" -m releases.win.json
minisign -V -p "$minisign_keys/update.pub" -m releases.win.json

prefix="https://github.com/$repo/releases/download/$tag/"
zip="HatebuReader-$tag-macos-arm64.zip"
"$sparkle_bin/generate_appcast" --account hatebureader \
  --maximum-deltas 0 --download-url-prefix "$prefix" "$work"
test "$(xmllint --xpath 'count(//enclosure)' appcast.xml)" = 1
test "$(xmllint --xpath 'string(//enclosure/@url)' appcast.xml)" = "$prefix$zip"
signature=$(xmllint --xpath 'string(//enclosure/@*[local-name()="edSignature"])' appcast.xml)
"$sparkle_bin/sign_update" --account hatebureader --verify "$zip" "$signature"
"$sparkle_bin/sign_update" --account hatebureader --verify appcast.xml

gh release upload "$tag" --repo "$repo" releases.win.json.minisig appcast.xml
```

`HatebuReader-<tag>-windows-x64.zip` は起動用の `HatebuReader.exe` を直下に、実行ファイルとライセンスを `current/` に収録します。macOS の ZIP は署名ツールがアプリを見つけられるよう、`Hatebu Reader.app` とライセンスを直下に収録します。両 OS とも全量更新を配布します。Windows の実行ファイルにコード署名は付けず、macOS の `.app` には Developer ID を使わないアドホック署名を付けます。

### 配布物と更新を実機で確かめる

公開された GitHub Release を読める検証用リポジトリを使い、専用の鍵で 2 つのバージョンを作ります。両 OS ともビルドに使った `GITHUB_REPOSITORY` の最新 Release を読みに行きます。検証用リポジトリの Actions でタグを順に push し、前節の `repo`、タグ、署名鍵を検証用に差し替えて署名・公開します。

1. 旧版の ZIP をブラウザーでダウンロードして展開します。Windows は `HatebuReader.exe` で起動し、macOS は `.app` を「アプリケーション」へ移して起動します。初回に出る警告と許可操作を確かめます。
2. 新版の配布前に、更新確認で最新版と分かることを確かめます。Windows では WebView2 の Cookie を残し、macOS では WKWebView に Cookie を保存します。
3. 新版を公開し、旧版で更新確認します。通知を閉じて通常終了し、再起動しても旧版であることを確かめます。更新を承認するとアプリが再起動して新版になり、Cookie が残ることを確かめます。Windows は ZIP 直下の起動用 `HatebuReader.exe` から新版を再度開けることも確認します。
4. macOS は Sparkle による更新後と、アプリを終了して開き直したときの両方で、初回警告の再許可なしに起動できることを確かめます。この結果を本番の公開条件にします。
5. 検証用 Release で署名を付けた後に `releases.win.json` と `appcast.xml` を変更し、更新の拒否を確認します。元の配布ファイルへ戻し、今度は全量パッケージと macOS の ZIP を変更して、インストールが拒否されて旧版を起動できることを確かめます。

配布物をローカルで作るには、各 OS で `cargo install cargo-about --locked --version 0.9.3 --features cli` を実行し、次のコマンドを使います。出力先は `dist/` です。以下では `Cargo.toml` のバージョンが `0.1.1` の場合を示します。`GITHUB_REPOSITORY` を省略すると `diffshare/HatebuReader` を参照します。

Windows（PowerShell 7 と .NET SDK 10 が必要）

```powershell
$env:GITHUB_REPOSITORY = '<owner>/<test-repo>'
$env:HATEBUREADER_WINDOWS_UPDATE_PUBLIC_KEY = '<minisign の公開鍵>'
cargo about generate --fail about.hbs | Set-Content -Encoding utf8 THIRD-PARTY-LICENSES.html
cargo build --release --locked
./scripts/package-windows.ps1 -Version 0.1.1 -Label v0.1.1
```

macOS（Apple Silicon）

```sh
export GITHUB_REPOSITORY='<owner>/<test-repo>'
export HATEBUREADER_MACOS_UPDATE_PUBLIC_KEY='<Sparkle の公開鍵>'
cargo about generate --fail about.hbs > THIRD-PARTY-LICENSES.html
cargo build --release --locked
bash scripts/package-macos.sh 0.1.1 v0.1.1
```

## 構成

- `src/main.rs`: GPUI のウィンドウ、一覧、操作、非同期取得状態
- `src/feed.rs`: RSS の URL、HTTP 取得、XML 解析、解析テスト
- `src/browser.rs`: WebView の初期化、表示領域と DPI の同期、履歴操作、リーダー表示の適用
- `src/browser_runtime_test.rs`: ローカルページを使用した WebView の統合テスト
- `assets/icons/`: ツールバーなどのアイコン（SVG、実行ファイルに埋め込む）
- `assets/icon/`: アプリアイコン（元の `icon.svg` と、そこから作った Windows 用 `icon.ico`、macOS 用 `icon.icns`）
- `build.rs`: Windows の実行ファイルにアプリアイコンを埋め込む
- `scripts/make-icons.ps1`: `icon.svg` から `icon.ico`・`icon.icns`・確認用の `icon-256.png` を作り直す（Windows 専用。Microsoft Edge で描画する）
- `assets/reader.js`: 抽出した本文で表示を置き換えるスクリプトと、その CSS
- `assets/readability/`: Mozilla Readability.js 0.6.0 とライセンス（npm の `@mozilla/readability` から無改変で同梱）
- `docs/images/`: README のスクリーンショット

GPUI は公開済みの `0.2.2` を使用しています。開発中の GitHub main とは API が異なります。
