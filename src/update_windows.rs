use crate::{BookmarkApp, MUTED, primary_button, secondary_button};
use anyhow::{Context as _, Result, ensure};
use gpui::{Context, Div, Task, div, prelude::*, rgb};
use minisign_verify::{PublicKey, Signature};
use reqwest::blocking::{Client, Response};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::mpsc::Sender,
    time::{Duration, SystemTime},
};
use tempfile::NamedTempFile;
use velopack::{
    UpdateInfo, UpdateManager, VelopackApp, VelopackAsset, VelopackAssetFeed,
    bundle::{Manifest, load_bundle_from_file},
    locator::{LocationContext, VelopackLocator, auto_locate_app_manifest},
    lockfile::LockFile,
    sources::UpdateSource,
};

const APP_ID: &str = "diffshare.HatebuReader";
const CHANNEL: &str = "win";
const MAIN_EXE: &str = "HatebuReader.exe";
const REPOSITORY: &str = match option_env!("GITHUB_REPOSITORY") {
    Some(repo) => repo,
    None => "diffshare/HatebuReader",
};
const FEED: &str = "releases.win.json";
const SIGNATURE: &str = "releases.win.json.minisig";
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
const METADATA_LIMIT: u64 = 1024 * 1024;
const SIGNATURE_LIMIT: u64 = 4096;
const PACKAGE_LIMIT: u64 = 256 * 1024 * 1024;

pub(super) fn initialize() {
    VelopackApp::build().set_auto_apply_on_startup(false).run();
}

pub(super) struct WindowsUpdater {
    state: State,
    public_key: PublicKey,
    last_check_path: PathBuf,
    last_check: Option<SystemTime>,
    _schedule: Task<()>,
}

enum State {
    Idle,
    Checking,
    Current,
    Available(Package),
    Downloading,
    Restarting { _pending: PendingRestart },
    Failed(&'static str),
}

struct PendingRestart {
    _lock: LockFile,
    _package: File,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Package {
    version: Version,
    filename: String,
    size: u64,
    sha256: [u8; 32],
}

impl Package {
    fn asset(&self) -> VelopackAsset {
        VelopackAsset {
            PackageId: APP_ID.into(),
            Version: self.version.to_string(),
            Type: "Full".into(),
            FileName: self.filename.clone(),
            SHA256: hex::encode(self.sha256),
            Size: self.size,
            ..Default::default()
        }
    }

    fn verify_file(&self, path: &Path) -> Result<File> {
        // FILE_SHARE_READ だけを許可し、検証したファイルを保持している間は書き換えを防ぐ。
        const FILE_SHARE_READ: u32 = 1;
        let mut file = File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)?;
        ensure!(
            file.metadata()?.len() == self.size,
            "パッケージのサイズが一致しません"
        );
        let mut digest = Sha256::new();
        let size = io::copy(&mut (&mut file).take(self.size + 1), &mut digest)?;
        let sha256: [u8; 32] = digest.finalize().into();
        ensure!(
            size == self.size && sha256 == self.sha256,
            "パッケージのサイズまたは SHA-256 が一致しません"
        );
        let manifest = load_bundle_from_file(path)?.read_manifest()?;
        ensure!(
            is_target_manifest(&manifest) && manifest.version == self.version,
            "パッケージ内の配布情報が一致しません"
        );
        Ok(file)
    }
}

impl BookmarkApp {
    pub(super) fn start_updater(&mut self, cx: &mut Context<Self>) {
        let Some(public_key) = option_env!("HATEBUREADER_WINDOWS_UPDATE_PUBLIC_KEY")
            .and_then(|key| PublicKey::from_base64(key.trim()).ok())
        else {
            return;
        };
        let Ok(_) = installed() else { return };
        let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") else {
            return;
        };
        let last_check_path = PathBuf::from(local_app_data)
            .join("hatebu-reader")
            .join("last-update-check");
        self.updater = Some(WindowsUpdater {
            state: State::Idle,
            public_key,
            last_check: fs::metadata(&last_check_path)
                .and_then(|file| file.modified())
                .ok(),
            last_check_path,
            _schedule: cx.spawn(async move |this, cx| {
                loop {
                    if this
                        .update(cx, |app, cx| app.check_for_update(false, cx))
                        .is_err()
                    {
                        break;
                    }
                    cx.background_executor()
                        .timer(Duration::from_secs(60))
                        .await;
                }
            }),
        });
        cx.notify();
    }

    fn check_for_update(&mut self, manual: bool, cx: &mut Context<Self>) {
        let Some(updater) = &mut self.updater else {
            return;
        };
        if matches!(
            updater.state,
            State::Checking | State::Downloading | State::Restarting { .. }
        ) {
            return;
        }
        let now = SystemTime::now();
        if !manual
            && updater.last_check.is_some_and(|last| {
                now.duration_since(last)
                    .is_ok_and(|age| age < CHECK_INTERVAL)
            })
        {
            return;
        }
        let previous = std::mem::replace(&mut updater.state, State::Checking);
        updater.last_check = Some(now);
        let stamp = updater.last_check_path.clone();
        let key = updater.public_key.clone();
        let task = cx.background_executor().spawn(async move {
            let result = (|| {
                fs::create_dir_all(stamp.parent().context("更新確認時刻の保存先がありません")?)?;
                fs::write(stamp, b"checked")?;
                Ok::<_, anyhow::Error>(())
            })();
            if let Err(error) = result {
                eprintln!("更新確認時刻を保存できませんでした: {error:#}");
            }
            latest_package(&client()?, &key, &installed()?.get_manifest_version())
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                if let Some(updater) = &mut app.updater {
                    updater.state = match result {
                        Ok(Some(package)) => State::Available(package),
                        Ok(None) if manual => State::Current,
                        Ok(None) => State::Idle,
                        Err(error) => {
                            eprintln!("更新を確認できませんでした: {error:#}");
                            if manual {
                                State::Failed("更新を確認できませんでした")
                            } else {
                                previous
                            }
                        }
                    };
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn restart_to_update(&mut self, cx: &mut Context<Self>) {
        let Some(updater) = &mut self.updater else {
            return;
        };
        let State::Available(package) = &updater.state else {
            return;
        };
        let package = package.clone();
        updater.state = State::Downloading;
        let key = updater.public_key.clone();
        let task = cx
            .background_executor()
            .spawn(async move { download_and_apply(package, &key) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                if let Some(updater) = &mut app.updater {
                    match result {
                        Ok(pending) => {
                            updater.state = State::Restarting { _pending: pending };
                            cx.quit();
                        }
                        Err(error) => {
                            eprintln!("更新を準備できませんでした: {error:#}");
                            updater.state = State::Failed("更新を準備できませんでした");
                            cx.notify();
                        }
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn update_controls(&self, cx: &mut Context<Self>) -> Option<Div> {
        let updater = self.updater.as_ref()?;
        let mut controls = div().flex_shrink_0().flex().flex_col().gap_2().text_sm();
        let status = match &updater.state {
            State::Idle => None,
            State::Checking => Some("更新を確認中…".into()),
            State::Current => Some("更新はありません".into()),
            State::Available(package) => {
                controls = controls.child(
                    primary_button("install-update", "再起動して更新")
                        .px_3()
                        .on_click(cx.listener(|app, _, _, cx| app.restart_to_update(cx))),
                );
                Some(format!("バージョン {} を利用できます", package.version))
            }
            State::Downloading => Some("更新を準備中…".into()),
            State::Restarting { .. } => Some("更新のために再起動しています…".into()),
            State::Failed(message) => Some((*message).into()),
        };
        if let Some(status) = status {
            controls = controls.child(div().text_xs().text_color(rgb(MUTED)).child(status));
        }
        if !matches!(
            updater.state,
            State::Checking | State::Downloading | State::Restarting { .. }
        ) {
            controls = controls.child(
                secondary_button("check-updates", "更新を確認")
                    .px_3()
                    .on_click(cx.listener(|app, _, _, cx| app.check_for_update(true, cx))),
            );
        }
        Some(controls)
    }
}

fn installed() -> Result<VelopackLocator> {
    let locator = auto_locate_app_manifest(LocationContext::FromCurrentExe)?;
    ensure!(
        locator.get_is_portable()
            && is_target_manifest(&locator.get_manifest())
            && locator.get_manifest_version_full_string() == env!("CARGO_PKG_VERSION")
            && locator.get_update_path() == locator.get_root_dir().join("Update.exe"),
        "実行中のアプリと更新可能な ZIP の配布情報が一致しません"
    );
    Ok(locator)
}

fn is_target_manifest(manifest: &Manifest) -> bool {
    manifest.id == APP_ID
        && manifest.channel == CHANNEL
        && manifest.os == "win"
        && manifest.machine_architecture == "x64"
        && manifest.main_exe.eq_ignore_ascii_case(MAIN_EXE)
}

fn client() -> Result<Client> {
    let (owner, repo) = REPOSITORY
        .split_once('/')
        .context("リポジトリ名に所有者がありません")?;
    ensure!(
        !owner.is_empty()
            && owner
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            && !repo.is_empty()
            && !matches!(repo, "." | "..")
            && repo
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte)),
        "リポジトリ名に使用できない文字があります"
    );
    Ok(Client::builder()
        .user_agent(concat!("HatebuReader/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() == 1
                && attempt.previous()[0].host_str() == Some("github.com")
                && attempt.url().scheme() == "https"
                && matches!(
                    attempt.url().host_str(),
                    Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com")
                )
            {
                attempt.follow()
            } else {
                attempt.error("予期しない更新先への転送")
            }
        }))
        .build()?)
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

fn latest_package(
    client: &Client,
    key: &PublicKey,
    installed: &Version,
) -> Result<Option<Package>> {
    let latest: GitHubRelease = serde_json::from_slice(&read_limited(
        client
            .get(format!(
                "https://api.github.com/repos/{REPOSITORY}/releases/latest"
            ))
            .header("Accept", "application/vnd.github+json")
            .send()?,
        METADATA_LIMIT,
    )?)?;
    ensure!(
        !latest.draft && !latest.prerelease,
        "最新安定版の公開情報ではありません"
    );
    let version = Version::parse(
        latest
            .tag_name
            .strip_prefix('v')
            .context("タグに v がありません")?,
    )?;
    ensure!(
        version.pre.is_empty() && version.build.is_empty(),
        "安定版のバージョンではありません"
    );
    if version <= *installed {
        return Ok(None);
    }
    let base = release_download(&version);
    let feed = read_limited(client.get(format!("{base}/{FEED}")).send()?, METADATA_LIMIT)?;
    let signature = read_limited(
        client.get(format!("{base}/{SIGNATURE}")).send()?,
        SIGNATURE_LIMIT,
    )?;
    package_from_signed_feed(&feed, &signature, key, version).map(Some)
}

fn release_download(version: &Version) -> String {
    format!("https://github.com/{REPOSITORY}/releases/download/v{version}")
}

fn read_limited(response: Response, limit: u64) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    response
        .error_for_status()?
        .take(limit + 1)
        .read_to_end(&mut body)?;
    ensure!(body.len() as u64 <= limit, "更新情報が上限を超えています");
    Ok(body)
}

fn package_from_signed_feed(
    feed: &[u8],
    signature: &[u8],
    key: &PublicKey,
    release: Version,
) -> Result<Package> {
    let signature = Signature::decode(std::str::from_utf8(signature)?)?;
    key.verify(feed, &signature, false)?;
    let feed: VelopackAssetFeed = serde_json::from_slice(feed)?;
    let version = release.to_string();
    let mut full = feed
        .Assets
        .into_iter()
        .filter(|asset| asset.PackageId == APP_ID && asset.Type == "Full");
    let mut target = None;
    for asset in &mut full {
        let asset_version = Version::parse(&asset.Version)?;
        ensure!(
            !asset_version.pre.is_empty() || asset_version <= release,
            "配布一覧に最新の安定版より新しい版があります"
        );
        if asset.Version == version {
            ensure!(target.is_none(), "全量パッケージが複数あります");
            target = Some(asset);
        }
    }
    let asset = target.context("最新安定版の全量パッケージがありません")?;
    let filename = format!("{APP_ID}-{release}-full.nupkg");
    ensure!(
        asset.FileName == filename,
        "全量パッケージのファイル名が一致しません"
    );
    ensure!(
        (1..=PACKAGE_LIMIT).contains(&asset.Size),
        "パッケージのサイズが範囲外です"
    );
    let mut sha256 = [0; 32];
    hex::decode_to_slice(&asset.SHA256, &mut sha256)?;
    Ok(Package {
        version: release,
        filename,
        sha256,
        size: asset.Size,
    })
}

struct ApprovedDownload {
    client: Client,
    package: Package,
}

impl ApprovedDownload {
    fn download(&self, path: &Path) -> Result<()> {
        let base = release_download(&self.package.version);
        let url = format!("{base}/{}", self.package.filename);
        let response = self
            .client
            .get(url)
            .timeout(Duration::from_secs(180))
            .send()?
            .error_for_status()?;
        if let Some(length) = response.content_length() {
            ensure!(length == self.package.size, "配布物のサイズが一致しません");
        }
        let mut file =
            NamedTempFile::new_in(path.parent().context("パッケージの保存先がありません")?)?;
        let size = io::copy(
            &mut response.take(self.package.size + 1),
            file.as_file_mut(),
        )?;
        ensure!(
            size == self.package.size,
            "取得したパッケージのサイズが一致しません"
        );
        file.as_file().sync_all()?;
        let file = file.into_temp_path();
        // Velopack は取得後すぐに Update.exe を取り出すため、渡す前に全量を検証する。
        drop(self.package.verify_file(&file)?);
        file.persist(path)?;
        Ok(())
    }
}

impl UpdateSource for ApprovedDownload {
    fn get_release_feed(
        &self,
        _: &str,
        _: &Manifest,
        _: &str,
    ) -> Result<VelopackAssetFeed, velopack::Error> {
        Err(velopack::Error::NotSupported(
            "更新確認は署名付きの配布一覧を使用します".into(),
        ))
    }

    fn download_release_entry(
        &self,
        asset: &VelopackAsset,
        path: &Path,
        _: Option<Sender<i16>>,
    ) -> Result<(), velopack::Error> {
        let expected = self.package.asset();
        if asset.PackageId != expected.PackageId
            || asset.Version != expected.Version
            || asset.Type != expected.Type
            || asset.FileName != expected.FileName
            || asset.SHA256 != expected.SHA256
            || asset.Size != expected.Size
        {
            return Err(velopack::Error::NotSupported(
                "確認済みの更新情報が一致しません".into(),
            ));
        }
        self.download(path)
            .map_err(|error| io::Error::other(error).into())
    }
}

fn download_and_apply(package: Package, key: &PublicKey) -> Result<PendingRestart> {
    let locator = installed()?;
    let client = client()?;
    ensure!(
        latest_package(&client, key, &locator.get_manifest_version())?.as_ref() == Some(&package),
        "最新の配布情報が変わりました。更新を確認し直してください"
    );
    let path = locator.get_packages_dir().join(&package.filename);
    {
        let _lock = locator.try_get_exclusive_lock()?;
        if path.try_exists()? && package.verify_file(&path).is_err() {
            fs::remove_file(&path).context("検証できなかった取得済みパッケージを削除できません")?;
        }
    }
    let update = UpdateInfo {
        TargetFullRelease: package.asset(),
        ..Default::default()
    };
    let manager = UpdateManager::new(
        ApprovedDownload {
            client,
            package: package.clone(),
        },
        None,
        None,
    )?;
    manager.download_updates(&update, None)?;

    let locator = installed()?;
    let lock = locator.try_get_exclusive_lock()?;
    ensure!(
        package.version > locator.get_manifest_version()
            && path == locator.get_packages_dir().join(&package.filename),
        "実行中の版やパッケージの保存先が変わりました"
    );
    let verified_file = package.verify_file(&path)?;
    manager.wait_exit_then_apply_updates(&update, false, true, [] as [&str; 0])?;
    // Update.exe はこのプロセスの終了を待つ。終了準備の間もファイルとロックを保持する。
    Ok(PendingRestart {
        _lock: lock,
        _package: verified_file,
    })
}

#[cfg(test)]
mod tests {
    use super::package_from_signed_feed;
    use minisign_verify::{PublicKey, Signature};
    use semver::Version;

    #[test]
    fn altered_feed_fails_signature_check() {
        let key =
            PublicKey::from_base64("RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3")
                .unwrap();
        // minisign-verify の公開テストベクター。署名対象は b"test"。
        let signature = concat!(
            "untrusted comment: signature from minisign secret key\n",
            "RUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\n",
            "trusted comment: timestamp:1633700835\tfile:test\tprehashed\n",
            "wLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ=="
        );
        key.verify(b"test", &Signature::decode(signature).unwrap(), false)
            .unwrap();
        let error = package_from_signed_feed(
            br#"{"Assets":[]}"#,
            signature.as_bytes(),
            &key,
            Version::new(1, 0, 0),
        )
        .unwrap_err();
        assert!(error.downcast_ref::<minisign_verify::Error>().is_some());
    }
}
