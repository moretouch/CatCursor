use semver::Version;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    process::Command,
    thread,
    time::{Duration, Instant},
};

const API: &str = "https://api.github.com/repos/moretouch/CatCursor/releases/latest";
const CURRENT: &str = match option_env!("CATCURSOR_TAG") {
    Some(tag) => tag,
    None => env!("CARGO_PKG_VERSION"),
};
#[cfg(windows)]
const PACKAGE: &str = "Windows-x64.exe";
#[cfg(target_os = "macos")]
const PACKAGE: &str = "macOS-universal.zip";

struct Release {
    tag: String,
    url: String,
    digest: String,
}
fn version(tag: &str) -> io::Result<Version> {
    Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(io::Error::other)
}
fn parse(data: &Value, current: &str) -> io::Result<Option<Release>> {
    let tag = data["tag_name"]
        .as_str()
        .ok_or_else(|| io::Error::other("无版本号"))?;
    let latest = version(tag)?;
    if data["draft"] == true
        || data["prerelease"] == true
        || !latest.pre.is_empty()
        || !latest.cmp_precedence(&version(current)?).is_gt()
    {
        return Ok(None);
    }
    let file = format!("CatCursor-{tag}-{PACKAGE}");
    let legacy = if cfg!(windows) {
        "CatCursor.exe"
    } else {
        "CatCursor-macOS-universal.zip"
    };
    let assets = data["assets"]
        .as_array()
        .ok_or_else(|| io::Error::other("无发布文件列表"))?;
    let (file, asset) = [file.as_str(), legacy]
        .into_iter()
        .find_map(|name| {
            assets
                .iter()
                .find(|a| a["name"] == name)
                .map(|asset| (name, asset))
        })
        .ok_or_else(|| io::Error::other("当前平台尚无发布包"))?;
    let digest = asset["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|d| d.len() == 64 && d.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or_else(|| io::Error::other("发布包缺少 SHA-256"))?;
    Ok(Some(Release {
        tag: tag.into(),
        url: format!("https://github.com/moretouch/CatCursor/releases/download/{tag}/{file}"),
        digest: digest.into(),
    }))
}
fn fetch(url: &str, limit: usize) -> io::Result<Vec<u8>> {
    #[cfg(windows)]
    let mut curl = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new(
            std::path::Path::new(
                &env::var_os("SystemRoot").ok_or_else(|| io::Error::other("找不到系统目录"))?,
            )
            .join("System32/curl.exe"),
        );
        c.creation_flags(0x08000000); // CREATE_NO_WINDOW
        c
    };
    #[cfg(target_os = "macos")]
    let mut curl = Command::new("/usr/bin/curl");
    let out = curl
        .args([
            "-q",
            "--proto",
            "=https",
            "-fsSL",
            "--connect-timeout",
            "10",
            "--max-time",
            "90",
            "--user-agent",
            "CatCursor",
            "--max-filesize",
            &limit.to_string(),
            url,
        ])
        .output()?;
    if !out.status.success() || out.stdout.len() > limit {
        return Err(io::Error::other("无法下载，请稍后重试"));
    }
    Ok(out.stdout)
}
fn check() -> io::Result<Option<Release>> {
    parse(&serde_json::from_slice(&fetch(API, 2 << 20)?)?, CURRENT)
}
fn verify(bytes: &[u8], digest: &str) -> io::Result<()> {
    if bytes.is_empty() || !format!("{:x}", Sha256::digest(bytes)).eq_ignore_ascii_case(digest) {
        return Err(io::Error::other("下载校验失败"));
    }
    Ok(())
}
fn install(release: Release) -> io::Result<()> {
    let bytes = fetch(&release.url, 64 << 20)?;
    verify(&bytes, &release.digest)?;
    let exe = env::current_exe()?;
    #[cfg(windows)]
    let target = exe.as_path();
    #[cfg(target_os = "macos")]
    let target = exe
        .ancestors()
        .nth(3)
        .filter(|p| {
            p.extension().is_some_and(|x| x == "app") && exe.ends_with("Contents/MacOS/CatCursor")
        })
        .ok_or_else(|| io::Error::other("请先将应用移至应用程序目录"))?;
    let stage = tempfile::tempdir_in(
        target
            .parent()
            .ok_or_else(|| io::Error::other("无安装目录"))?,
    )?;
    #[cfg(windows)]
    let (new, backup, mut launch) = {
        let new = stage.path().join("CatCursor.exe");
        fs::write(&new, bytes)?;
        let pid = std::process::id().to_string();
        let mut launch = Command::new(target);
        launch.args(["--after-update", &pid]);
        (new, target.with_extension(format!("exe.{pid}.old")), launch)
    };
    #[cfg(target_os = "macos")]
    let (new, backup, mut launch) = {
        let zip = stage.path().join("app.zip");
        fs::write(&zip, bytes)?;
        let new = stage.path().join("猫猫光标.app");
        if !Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(zip)
            .arg(stage.path())
            .status()?
            .success()
            || !new.join("Contents/MacOS/CatCursor").is_file()
            || !Command::new("/usr/bin/codesign")
                .args(["--verify", "--strict"])
                .arg(&new)
                .status()?
                .success()
        {
            return Err(io::Error::other("应用验证失败"));
        }
        let mut launch = Command::new("/usr/bin/open");
        launch.arg("-n").arg(target);
        (new, stage.path().join("previous.app"), launch)
    };
    replace(stage, target, &new, &backup, || {
        #[cfg(windows)]
        {
            launch.spawn().map(|_| ())
        }
        #[cfg(target_os = "macos")]
        {
            if launch.status()?.success() {
                Ok(())
            } else {
                Err(io::Error::other("无法重新启动"))
            }
        }
    })
}

fn replace(
    stage: tempfile::TempDir,
    target: &std::path::Path,
    new: &std::path::Path,
    backup: &std::path::Path,
    start: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    if backup.exists() {
        return Err(io::Error::other("旧版本备份已存在"));
    }
    fs::rename(target, backup)?;
    let result = fs::rename(new, target).and_then(|_| {
        if let Err(e) = start() {
            fs::rename(target, new)?;
            return Err(e);
        }
        Ok(())
    });
    if result.is_err() {
        // Never discard the old bundle if even rollback failed.
        if target.exists() || fs::rename(backup, target).is_err() {
            let _ = stage.keep();
            return Err(io::Error::other(format!(
                "请从 {} 恢复旧版",
                backup.display()
            )));
        }
    }
    result
}

// Only the UI thread changes state. Network and filesystem work never block animation.
enum Event {
    Checked(Option<Release>),
    Restart,
}
#[derive(Default)]
pub struct Updates {
    worker: Option<thread::JoinHandle<io::Result<Event>>>,
    available: Option<Release>,
    next: Option<Instant>,
    pub label: String,
    installing: bool,
}
impl Updates {
    pub fn click(&mut self) {
        if self.worker.is_some() {
            return;
        }
        if let Some(release) = self.available.take() {
            self.installing = true;
            self.label = "正在升级…".into();
            self.worker = Some(thread::spawn(move || {
                install(release).map(|_| Event::Restart)
            }));
        } else {
            self.label = "正在检查更新…".into();
            self.worker = Some(thread::spawn(|| check().map(Event::Checked)));
        }
    }
    pub fn poll(&mut self) -> bool {
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            self.installing = false;
            let result = self
                .worker
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(io::Error::other("更新任务异常")));
            self.next = Some(
                Instant::now() + Duration::from_secs(if result.is_err() { 3600 } else { 86400 }),
            );
            self.label = match result {
                Ok(Event::Restart) => return true,
                Ok(Event::Checked(Some(r))) => {
                    let text = format!("一键升级到 {} 并重启", r.tag);
                    self.available = Some(r);
                    text
                }
                Ok(Event::Checked(None)) => format!("检查更新（{} 已是最新）", CURRENT),
                Err(e) => format!("重新检查更新（{e}）"),
            };
        }
        if self.worker.is_none() && self.next.is_none_or(|t| Instant::now() >= t) {
            self.available = None;
            self.click();
        }
        false
    }
    pub fn available(&self) -> bool {
        self.available.is_some()
    }
    pub fn installing(&self) -> bool {
        self.installing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_newer_stable_platform_assets() {
        let mut data = serde_json::json!({"tag_name":"v0.10.0","assets":[{"name":format!("CatCursor-v0.10.0-{PACKAGE}"),"digest":format!("sha256:{}","a".repeat(64))}]});
        assert!(parse(&data, "0.9.9").unwrap().is_some());
        assert!(parse(&data, "v0.10.0").unwrap().is_none());
        assert!(parse(&data, "1.0.0").unwrap().is_none());
        data["prerelease"] = true.into();
        assert!(parse(&data, "0.9.9").unwrap().is_none());
        data["prerelease"] = false.into();
        data["assets"][0]["digest"] = Value::Null;
        assert!(parse(&data, "0.9.9").is_err());
        data["assets"] = serde_json::json!([]);
        assert!(parse(&data, "0.9.9").is_err());
    }
    #[test]
    fn legacy_and_wrong_platform() {
        let mut data = serde_json::json!({"tag_name":"v0.2.1","assets":[{"name":"CatCursor.exe","digest":format!("sha256:{}","a".repeat(64))}]});
        assert_eq!(parse(&data, "0.2.0").is_ok(), cfg!(windows));
        data["assets"][0]["name"] = "CatCursor-macOS-universal.zip".into();
        assert_eq!(parse(&data, "0.2.0").is_ok(), cfg!(target_os = "macos"));
    }
    #[test]
    fn failed_restart_restores_previous_file() {
        let root = tempfile::tempdir().unwrap();
        let target = root.path().join("app");
        let stage = tempfile::tempdir_in(root.path()).unwrap();
        let new = stage.path().join("new");
        let backup = stage.path().join("old");
        fs::write(&target, b"old").unwrap();
        fs::write(&new, b"new").unwrap();
        let result = replace(stage, &target, &new, &backup, || {
            assert_eq!(fs::read(&target).unwrap(), b"new");
            Err(io::Error::other("launch failed"))
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&target).unwrap(), b"old");
    }
    #[test]
    fn reject_corrupt_download() {
        let digest = format!("{:x}", Sha256::digest(b"release"));
        assert!(verify(b"release", &digest).is_ok());
        assert!(verify(b"modified", &digest).is_err());
    }
}
