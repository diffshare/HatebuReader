#!/usr/bin/env bash
set -euo pipefail

version=${1:?Cargo.toml の version を指定してください}
label=${2:?配布ファイルのラベルを指定してください}
public_key=${HATEBUREADER_MACOS_UPDATE_PUBLIC_KEY:?Sparkle の公開鍵を設定してください}
repository=${GITHUB_REPOSITORY:-diffshare/HatebuReader}
[[ "$public_key" =~ ^[A-Za-z0-9+/]{43}=$ ]]
[[ "$repository" =~ ^[A-Za-z0-9_-]+/[A-Za-z0-9_.-]+$ ]]

cd "$(dirname "$0")/.."
mkdir -p .tools dist
work=$(mktemp -d "$PWD/.tools/package-macos.XXXXXXXX")
trap 'rm -rf "$work"' EXIT

sparkle_archive='Sparkle-2.9.6.tar.xz'
sparkle_sha256='52bf9e88cdd972fc0c81501377a880e90d47031bd8ca5462488f843e2609e192'
curl --fail --location --silent --show-error \
    "https://github.com/sparkle-project/Sparkle/releases/download/2.9.6/$sparkle_archive" \
    --output "$work/$sparkle_archive"
(
    cd "$work"
    printf '%s  %s\n' "$sparkle_sha256" "$sparkle_archive" | shasum -a 256 -c
    tar -xf "$sparkle_archive" ./Sparkle.framework ./LICENSE
)

stage="$work/package"
app="$stage/Hatebu Reader.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$app/Contents/Frameworks"
lipo target/release/hatebu-reader -verify_arch arm64
cp target/release/hatebu-reader "$app/Contents/MacOS/hatebu-reader"
cp assets/icon/icon.icns "$app/Contents/Resources/icon.icns"
ditto "$work/Sparkle.framework" "$app/Contents/Frameworks/Sparkle.framework"
cp "$work/LICENSE" "$app/Contents/Resources/Sparkle-LICENSE.txt"
cp LICENSE README.md THIRD-PARTY-LICENSES.html "$stage/"
cp assets/readability/LICENSE.md "$stage/Readability-LICENSE.md"
cp "$work/LICENSE" "$stage/Sparkle-LICENSE.txt"

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Hatebu Reader</string>
  <key>CFBundleDisplayName</key><string>Hatebu Reader</string>
  <key>CFBundleIdentifier</key><string>io.github.diffshare.HatebuReader</string>
  <key>CFBundleExecutable</key><string>hatebu-reader</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.news</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>SUFeedURL</key><string>https://github.com/$repository/releases/latest/download/appcast.xml</string>
  <key>SUPublicEDKey</key><string>$public_key</string>
  <key>SUEnableAutomaticChecks</key><true/>
  <key>SUAllowsAutomaticUpdates</key><false/>
  <key>SUVerifyUpdateBeforeExtraction</key><true/>
  <key>SURequireSignedFeed</key><true/>
  <key>SUSignedFeedFailureExpirationInterval</key><integer>0</integer>
</dict>
</plist>
EOF
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"

zip="dist/HatebuReader-$label-macos-arm64.zip"
ditto -c -k --no-xattrs "$stage" "$zip"
ditto -x -k "$zip" "$work/extracted"
unpacked_app="$work/extracted/Hatebu Reader.app"
framework="$unpacked_app/Contents/Frameworks/Sparkle.framework"
test -L "$framework/Versions/Current"
test -L "$framework/Sparkle"
test -x "$framework/Versions/Current/Autoupdate"
codesign --verify --deep --strict "$unpacked_app"
