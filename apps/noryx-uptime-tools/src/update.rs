//! Opt-in installation of stable releases from the project's fixed GitHub repository.
use anyhow::{Context, Result, ensure};
use semver::Version;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
#[cfg(windows)]
use std::io::{Seek, SeekFrom};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

#[cfg(target_os = "linux")]
mod appimage;
mod history;
pub mod test_mode;

const REPO: &str = "mKpwnz/noryx-uptime-tools";
#[cfg(windows)]
const ASSET: &str = "noryx-uptime-tools.exe";
#[cfg(target_os = "linux")]
const ASSET: &str = "noryx-uptime-tools-linux-x64.AppImage";
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const ASSET: &str = "noryx-uptime-tools-macos-arm64";
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
const ASSET: &str = "noryx-uptime-tools-macos-x64";
const MAX_EXE: u64 = 512 * 1024 * 1024;
const BLOCK: usize = 65536;

#[derive(Clone, Debug, Serialize)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub digest: String,
    pub size: u64,
    pub notes: String,
    #[serde(skip)]
    local_file: Option<PathBuf>,
}
pub struct Prepared {
    pub release: Release,
    stage: PathBuf,
    target: PathBuf,
    previous_hash: String,
    folder: PathBuf,
}
impl Drop for Prepared {
    fn drop(&mut self) {
        // This is the single file created by this download job, never a recursive cleanup.
        let _ = fs::remove_file(&self.stage);
        let _ = fs::remove_dir(&self.folder);
    }
}

fn client(download: bool) -> Result<http::blocking::Client> {
    let redirects = if download {
        http::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 || !trusted_host(attempt.url()) {
                attempt.error("Untrusted update redirect")
            } else {
                attempt.follow()
            }
        })
    } else {
        http::redirect::Policy::none()
    };
    Ok(http::blocking::Client::builder()
        .no_proxy()
        .user_agent(format!("NORYX-Uptime-Tools/{}", env!("CARGO_PKG_VERSION")))
        .redirect(redirects)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(if download { 300 } else { 15 }))
        .build()?)
}
fn trusted_host(url: &http::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none_or(|p| p == 443)
        && matches!(
            url.host_str(),
            Some(
                "github.com"
                    | "release-assets.githubusercontent.com"
                    | "objects.githubusercontent.com"
            )
        )
}
fn versioned_asset(version: &str) -> String {
    let platform = if cfg!(windows) {
        "windows-x64.exe"
    } else if cfg!(target_os = "linux") {
        "linux-x64.AppImage"
    } else if cfg!(target_arch = "aarch64") {
        "macos-arm64.dmg"
    } else {
        "macos-x64.dmg"
    };
    format!("noryx-uptime-tools-v{version}-{platform}")
}
fn trusted_asset(value: &str, tag: &str) -> bool {
    let Ok(url) = http::Url::parse(value) else {
        return false;
    };
    trusted_host(&url)
        && url.host_str() == Some("github.com")
        && url.query().is_none()
        && url.fragment().is_none()
        && [
            ASSET.to_owned(),
            versioned_asset(tag.strip_prefix('v').unwrap_or(tag)),
        ]
        .iter()
        .any(|name| url.path() == format!("/{REPO}/releases/download/{tag}/{name}"))
}
fn release_notes(body: Option<&str>) -> String {
    let text: String = body
        .unwrap_or_default()
        .chars()
        .filter(|ch| !ch.is_control() || matches!(ch, '\n' | '\t'))
        .take(8000)
        .collect();
    if text.trim().is_empty() {
        "No release notes were published for this version.".into()
    } else {
        text
    }
}
pub fn parse_release(data: &Value, current: &str) -> Result<Option<Release>> {
    if data["draft"].as_bool() != Some(false) || data["prerelease"].as_bool() != Some(false) {
        return Ok(None);
    }
    let tag = data["tag_name"]
        .as_str()
        .context("Release tag unavailable")?;
    ensure!(tag.len() <= 64, "Release tag too long");
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).context(
        "The latest release has an invalid version tag. Open downloads to update manually",
    )?;
    if !version.pre.is_empty() || version <= Version::parse(current)? {
        return Ok(None);
    }
    let assets = data["assets"]
        .as_array()
        .context("Release assets unavailable")?;
    ensure!(assets.len() <= 64, "Release has too many assets");
    let canonical = versioned_asset(&version.to_string());
    let matching = |name: &str| {
        assets
            .iter()
            .filter(|asset| {
                asset["name"].as_str() == Some(name) && asset["state"].as_str() == Some("uploaded")
            })
            .collect::<Vec<_>>()
    };
    let versioned = matching(&canonical);
    let legacy = matching(ASSET);
    ensure!(
        versioned.len() <= 1 && legacy.len() <= 1,
        "Release contains duplicate update files"
    );
    let asset = versioned
        .first()
        .or_else(|| legacy.first())
        .context("This release does not provide an update for this platform")?;
    let url = asset["browser_download_url"]
        .as_str()
        .context("Download URL unavailable")?;
    ensure!(trusted_asset(url, tag), "Unexpected release download URL");
    let digest = asset["digest"]
        .as_str()
        .context("GitHub asset checksum unavailable")?
        .to_ascii_lowercase();
    let hex = digest
        .strip_prefix("sha256:")
        .context("Unsupported checksum type")?;
    ensure!(
        hex.len() == 64 && hex.bytes().all(|c| c.is_ascii_hexdigit()),
        "Invalid GitHub checksum"
    );
    let size = asset["size"]
        .as_u64()
        .context("Download size unavailable")?;
    ensure!((256..=MAX_EXE).contains(&size), "Unsupported download size");
    Ok(Some(Release {
        version: version.to_string(),
        url: url.into(),
        digest,
        size,
        notes: release_notes(data["body"].as_str()),
        local_file: None,
    }))
}
pub fn check() -> Result<Option<Release>> {
    if test_mode::active() {
        return test_mode::offer();
    }
    let client = client(false)?;
    let response = client
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2026-03-10")
        .send()?;
    if response.status().as_u16() == 404 {
        return Ok(None);
    }
    let latest = response_json(response)?;
    let Some(release) = parse_release(&latest, env!("CARGO_PKG_VERSION"))? else {
        return Ok(None);
    };
    Ok(Some(history::include(
        release,
        &latest,
        env!("CARGO_PKG_VERSION"),
        |page| {
            let response = client
                .get(format!(
                    "https://api.github.com/repos/{REPO}/releases?per_page=50&page={page}"
                ))
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2026-03-10")
                .send()?;
            let more = response
                .headers()
                .get("link")
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| value.contains("rel=\"next\""));
            match response_json(response)? {
                Value::Array(releases) => Ok((releases, more)),
                _ => anyhow::bail!("Release history is not a list"),
            }
        },
    )))
}
fn response_json(response: http::blocking::Response) -> Result<Value> {
    let response = response.error_for_status()?;
    ensure!(response.status().is_success(), "Unexpected GitHub response");
    let mut bytes = Vec::new();
    response.take(2 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 2 * 1024 * 1024, "Release response too large");
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn hash_file(path: &Path) -> Result<String> {
    crate::save::regular_path(path)?;
    ensure!(
        fs::metadata(path)?.len() <= MAX_EXE,
        "Executable exceeds update limit"
    );
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut total = 0;
    let mut buffer = vec![0; BLOCK];
    for _ in 0..=MAX_EXE {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok(format!("sha256:{:x}", hash.finalize()));
        }
        total += n as u64;
        ensure!(total <= MAX_EXE, "Executable grew beyond update limit");
        hash.update(&buffer[..n]);
    }
    anyhow::bail!("Executable read limit reached")
}
#[cfg(windows)]
fn verify_executable(path: &Path) -> Result<()> {
    let mut file = fs::File::open(path)?;
    let length = file.metadata()?.len();
    let mut dos = [0; 64];
    file.read_exact(&mut dos)?;
    ensure!(&dos[..2] == b"MZ", "Download is not a Windows executable");
    let offset = u32::from_le_bytes(dos[60..64].try_into()?) as u64;
    ensure!(
        (64..=4 * 1024 * 1024).contains(&offset) && offset + 26 <= length,
        "Invalid PE header offset"
    );
    file.seek(SeekFrom::Start(offset))?;
    let mut pe = [0; 26];
    file.read_exact(&mut pe)?;
    ensure!(
        &pe[..4] == b"PE\0\0"
            && u16::from_le_bytes(pe[4..6].try_into()?) == 0x8664
            && u16::from_le_bytes(pe[24..26].try_into()?) == 0x20b,
        "Update must be a Windows x64 executable"
    );
    Ok(())
}
fn write_download(
    mut stream: impl Read,
    file: &mut fs::File,
    release: &Release,
    progress: crate::progress::Reporter<'_>,
) -> Result<()> {
    let mut bytes = vec![0; BLOCK];
    let mut total = 0u64;
    let mut hash = Sha256::new();
    ensure!(
        (1..=MAX_EXE).contains(&release.size),
        "Unsupported download size"
    );
    let mut next_report = 0;
    // Every nonempty read advances by at least one byte, even with fragmented HTTP/2 frames.
    for _ in 0..=release.size {
        let limit = (release.size - total + 1).min(BLOCK as u64) as usize;
        let n = stream.read(&mut bytes[..limit])?;
        if n == 0 {
            break;
        }
        total += n as u64;
        ensure!(
            total <= release.size && total <= MAX_EXE,
            "Download exceeds its declared size"
        );
        file.write_all(&bytes[..n])?;
        hash.update(&bytes[..n]);
        if total >= next_report {
            next_report = total + 8 * BLOCK as u64;
            progress(&format!(
                "Downloaded {:.1} / {:.1} MB",
                total as f64 / 1048576.,
                release.size as f64 / 1048576.
            ));
        }
    }
    ensure!(total == release.size, "Download is incomplete");
    ensure!(
        format!("sha256:{:x}", hash.finalize()) == release.digest,
        "Update checksum does not match the expected package"
    );
    file.sync_all()?;
    executable_permissions(file)?;
    Ok(())
}

fn update_target() -> Result<PathBuf> {
    #[cfg(target_os = "linux")]
    return appimage::target();
    #[cfg(not(target_os = "linux"))]
    Ok(std::env::current_exe()?.canonicalize()?)
}

pub fn download(release: Release, progress: crate::progress::Reporter<'_>) -> Result<Prepared> {
    let tag = format!("v{}", release.version);
    ensure!(
        release.local_file.is_some()
            || trusted_asset(&release.url, &tag)
            || trusted_asset(&release.url, &release.version),
        "Untrusted update URL"
    );
    let target = update_target()?;
    let previous_hash = hash_file(&target)?;
    let cache = crate::avatars::cache_directory()
        .context("LOCALAPPDATA unavailable")?
        .with_file_name("updates");
    fs::create_dir_all(&cache)?;
    crate::save::regular_path(&cache)?;
    let folder = cache.join(uuid::Uuid::new_v4().to_string());
    fs::create_dir(&folder)?;
    let prepared = Prepared {
        stage: folder.join(ASSET),
        folder,
        target,
        previous_hash,
        release,
    };
    crate::progress::phase(
        progress,
        "download",
        &if prepared.release.local_file.is_some() {
            "Reading the local test package (no GitHub release)".into()
        } else {
            format!("Downloading v{} from GitHub", prepared.release.version)
        },
    );
    let stream: Box<dyn Read> = if let Some(path) = &prepared.release.local_file {
        test_mode::validate(path)?;
        Box::new(fs::File::open(path)?)
    } else {
        let response = client(true)?
            .get(&prepared.release.url)
            .send()?
            .error_for_status()?;
        ensure!(response.status().is_success(), "Unexpected asset response");
        ensure!(
            response
                .content_length()
                .is_none_or(|n| n == prepared.release.size),
            "Asset size changed"
        );
        Box::new(response)
    };
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&prepared.stage)?;
    write_download(stream, &mut file, &prepared.release, progress)?;
    drop(file);
    crate::progress::phase(
        progress,
        "verify",
        "Checking the executable and expected package checksum",
    );
    ensure!(
        hash_file(&prepared.stage)? == prepared.release.digest,
        "Staged update changed"
    );
    verify_executable(&prepared.stage)?;
    Ok(prepared)
}

fn copy_new(source: &Path, destination: &Path, expected: &str) -> Result<()> {
    let mut from = fs::File::open(source)?;
    let mut to = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(destination)?;
    let size = std::io::copy(
        &mut std::io::Read::by_ref(&mut from).take(MAX_EXE + 1),
        &mut to,
    )?;
    ensure!(size <= MAX_EXE, "Backup exceeds limit");
    to.sync_all()?;
    executable_permissions(&to)?;
    drop(to);
    ensure!(
        hash_file(destination)? == expected,
        "Executable backup verification failed"
    );
    Ok(())
}
#[cfg(windows)]
fn restore(backup: &Path, target: &Path, old_hash: &str, new_hash: &str) -> Result<()> {
    ensure!(hash_file(backup)? == old_hash, "Rollback copy changed");
    let current = if target.exists() {
        Some(hash_file(target)?)
    } else {
        None
    };
    if current.as_deref() == Some(old_hash) {
        fs::remove_file(backup)?;
        return Ok(());
    }
    ensure!(
        current.as_deref().is_none_or(|v| v == new_hash),
        "Executable changed externally; backup kept at {}",
        backup.display()
    );
    use std::os::windows::ffi::OsStrExt;
    let from: Vec<u16> = backup.as_os_str().encode_wide().chain(Some(0)).collect();
    let to: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    // SAFETY: NUL-terminated paths are a verified backup and this app's captured executable.
    ensure!(
        unsafe {
            MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } != 0,
        "Could not restore executable backup: {}",
        std::io::Error::last_os_error()
    );
    Ok(())
}
pub fn install(prepared: Prepared, progress: crate::progress::Reporter<'_>) -> Result<()> {
    ensure!(
        update_target()? == prepared.target
            && hash_file(&prepared.target)? == prepared.previous_hash,
        "Running executable changed; restart the app before updating"
    );
    ensure!(
        hash_file(&prepared.stage)? == prepared.release.digest,
        "Update changed before installation"
    );
    verify_executable(&prepared.stage)?;
    let parent = prepared
        .target
        .parent()
        .context("Executable folder unavailable")?;
    let backup = parent.join(format!(".noryx-rollback-{}.exe", uuid::Uuid::new_v4()));
    copy_new(&prepared.target, &backup, &prepared.previous_hash)
        .context("Cannot write next to the executable; move the app to a writable folder")?;
    copy_new(
        &prepared.target,
        &prepared.folder.join("previous.exe"),
        &prepared.previous_hash,
    )?;
    crate::progress::phase(
        progress,
        "install",
        "Installing the verified update and restarting",
    );
    #[cfg(target_os = "linux")]
    let replacement = appimage::replace(&prepared);
    #[cfg(not(target_os = "linux"))]
    let replacement = self_replace::self_replace(&prepared.stage).map_err(anyhow::Error::from);
    let restarted = replacement.and_then(|_| {
        let mut command = Command::new(&prepared.target);
        command
            .args([
                "--restart-after-update",
                &std::process::id().to_string(),
                &process_start()?.to_string(),
            ])
            .current_dir(parent)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        hide_console(&mut command);
        command.spawn().context("Cannot start the updated app")?;
        test_mode::installed(&prepared.release.digest)?;
        Ok(())
    });
    if let Err(error) = restarted {
        restore(
            &backup,
            &prepared.target,
            &prepared.previous_hash,
            &prepared.release.digest,
        )
        .context("Update failed and rollback requires attention")?;
        return Err(error.context("Update could not restart; the previous executable was restored"));
    }
    // The verified previous.exe remains in this private update job for recovery.
    let _ = fs::remove_file(backup);
    Ok(())
}

#[cfg(windows)]
fn start_time(handle: windows_sys::Win32::Foundation::HANDLE) -> Result<u64> {
    use windows_sys::Win32::{Foundation::FILETIME, System::Threading::GetProcessTimes};
    let mut times = [FILETIME::default(); 4];
    // SAFETY: the OS process handle and four distinct output records have the required layout.
    ensure!(
        unsafe {
            GetProcessTimes(
                handle,
                &mut times[0],
                &mut times[1],
                &mut times[2],
                &mut times[3],
            )
        } != 0,
        "Cannot verify update parent identity"
    );
    Ok(((times[0].dwHighDateTime as u64) << 32) | times[0].dwLowDateTime as u64)
}
#[cfg(windows)]
fn process_start() -> Result<u64> {
    // SAFETY: this pseudo-handle always refers to this process and must not be closed.
    start_time(unsafe { windows_sys::Win32::System::Threading::GetCurrentProcess() })
}
#[cfg(windows)]
pub fn wait_for_parent(pid: u32, expected_start: u64) -> Result<()> {
    use windows_sys::Win32::{Foundation::*, System::Threading::*};
    ensure!(
        pid != 0 && pid != std::process::id() && expected_start > 0,
        "Invalid update parent identity"
    );
    // SAFETY: query and wait only; this never terminates or modifies the parent.
    let handle = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        )
    };
    if handle.is_null() {
        ensure!(
            unsafe { GetLastError() } == ERROR_INVALID_PARAMETER,
            "Cannot wait for the previous app"
        );
        return Ok(());
    }
    let result = (|| {
        if start_time(handle)? != expected_start {
            return Ok(());
        }
        // SAFETY: valid owned process handle, finite 45-second bound.
        ensure!(
            unsafe { WaitForSingleObject(handle, 45000) } == WAIT_OBJECT_0,
            "Previous app did not exit in time"
        );
        Ok(())
    })();
    // SAFETY: this function owns exactly one successful OpenProcess handle.
    unsafe {
        CloseHandle(handle);
    }
    result
}

fn hide_console(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    #[cfg(not(windows))]
    let _ = command;
}
fn executable_permissions(file: &fs::File) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o755))?;
    }
    #[cfg(not(unix))]
    let _ = file;
    Ok(())
}
#[cfg(target_os = "linux")]
fn verify_executable(path: &Path) -> Result<()> {
    let mut bytes = [0; 64];
    fs::File::open(path)?.read_exact(&mut bytes)?;
    ensure!(
        &bytes[..4] == b"\x7fELF"
            && bytes[4] == 2
            && bytes[5] == 1
            && matches!(u16::from_le_bytes([bytes[16], bytes[17]]), 2 | 3)
            && u16::from_le_bytes([bytes[18], bytes[19]]) == 62,
        "Update must be a Linux x64 executable"
    );
    Ok(())
}
#[cfg(unix)]
fn restore(backup: &Path, target: &Path, old_hash: &str, new_hash: &str) -> Result<()> {
    ensure!(hash_file(backup)? == old_hash, "Rollback copy changed");
    if target.exists() {
        let current = hash_file(target)?;
        ensure!(
            current == old_hash || current == new_hash,
            "Executable changed externally; backup retained"
        );
        if current == old_hash {
            fs::remove_file(backup)?;
            return Ok(());
        }
    }
    fs::rename(backup, target)?;
    Ok(())
}
#[cfg(target_os = "linux")]
fn linux_start(pid: u32) -> Result<u64> {
    let text = fs::read_to_string(format!("/proc/{pid}/stat"))?;
    linux_stat_start(&text)
}
#[cfg(target_os = "linux")]
fn linux_stat_start(text: &str) -> Result<u64> {
    ensure!(text.len() <= 65536, "Unexpected process stat size");
    let mut fields = text
        .rsplit_once(')')
        .context("Invalid process stat")?
        .1
        .split_whitespace();
    let state = fields.next().context("Missing process state")?;
    let start = fields
        .nth(18)
        .context("Missing process start time")?
        .parse()
        .context("Invalid process start time")?;
    // Exited parents may remain as zombies until their launcher reaps them.
    if matches!(state, "Z" | "X" | "x") {
        return Ok(0);
    }
    Ok(start)
}
#[cfg(target_os = "linux")]
fn process_start() -> Result<u64> {
    linux_start(std::process::id())
}
#[cfg(target_os = "linux")]
pub fn wait_for_parent(pid: u32, expected_start: u64) -> Result<()> {
    ensure!(
        pid > 0 && pid != std::process::id() && expected_start > 0,
        "Invalid update parent identity"
    );
    for _ in 0..450 {
        match linux_start(pid) {
            Ok(start) if start == expected_start => std::thread::sleep(Duration::from_millis(100)),
            Ok(_) => return Ok(()),
            Err(error)
                if error
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
            {
                return Ok(());
            }
            Err(error) => return Err(error),
        }
    }
    anyhow::bail!("Previous app did not exit in time")
}

#[cfg(target_os = "macos")]
fn verify_executable(_: &Path) -> Result<()> {
    anyhow::bail!("macOS update signing and packaging are not enabled yet")
}
#[cfg(target_os = "macos")]
fn process_start() -> Result<u64> {
    anyhow::bail!("macOS process identity support requires platform validation")
}
#[cfg(target_os = "macos")]
pub fn wait_for_parent(_: u32, _: u64) -> Result<()> {
    anyhow::bail!("macOS restart support requires platform validation")
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn release() -> Value {
        json!({"tag_name":"v0.1.2","draft":false,"prerelease":false,"assets":[{"name":ASSET,"state":"uploaded","size":4096,"digest":format!("sha256:{}", "a".repeat(64)),"browser_download_url":format!("https://github.com/{REPO}/releases/download/v0.1.2/{ASSET}")}]})
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_parent_identity_distinguishes_running_and_exited_processes() {
        let prefix = format!("42 (name with ) spaces) R {}", "0 ".repeat(18));
        let running = format!("{prefix}12345 0");
        assert_eq!(linux_stat_start(&running).unwrap(), 12345);
        assert_eq!(
            linux_stat_start(&running.replacen(") R ", ") Z ", 1)).unwrap(),
            0
        );
        assert_eq!(
            linux_stat_start(&running.replacen(") R ", ") X ", 1)).unwrap(),
            0
        );
        assert!(linux_stat_start("malformed").is_err());
        assert!(linux_stat_start("42 (name) R 0").is_err());
    }
    #[test]
    fn release_notes_are_bounded_plain_text_with_a_clear_fallback() {
        assert!(release_notes(None).contains("No release notes"));
        assert_eq!(release_notes(Some("One\nTwo\u{0000}")), "One\nTwo");
        assert_eq!(release_notes(Some(&"a".repeat(9000))).len(), 8000);
    }
    #[test]
    fn newer_stable_exe_requires_exact_repository_and_digest() {
        let mut data = release();
        assert!(parse_release(&data, "0.1.1").unwrap().is_some());
        assert!(parse_release(&data, "0.1.2").unwrap().is_none());
        data["assets"][0]["digest"] = Value::Null;
        assert!(parse_release(&data, "0.1.1").is_err());
        data = release();
        data["assets"][0]["browser_download_url"] =
            "https://example.com/noryx-uptime-tools.exe".into();
        assert!(parse_release(&data, "0.1.1").is_err());
        data = release();
        data["draft"] = true.into();
        assert!(parse_release(&data, "0.1.1").unwrap().is_none());
        data = release();
        data["prerelease"] = true.into();
        assert!(parse_release(&data, "0.1.1").unwrap().is_none());
    }
    #[test]
    fn versioned_download_is_preferred_and_legacy_alias_remains_compatible() {
        let mut data = release();
        let mut canonical = data["assets"][0].clone();
        let name = versioned_asset("0.1.2");
        canonical["name"] = name.clone().into();
        let url = format!("https://github.com/{REPO}/releases/download/v0.1.2/{name}");
        canonical["browser_download_url"] = url.clone().into();
        data["assets"]
            .as_array_mut()
            .unwrap()
            .push(canonical.clone());
        assert_eq!(parse_release(&data, "0.1.1").unwrap().unwrap().url, url);
        data["assets"].as_array_mut().unwrap().push(canonical);
        assert!(parse_release(&data, "0.1.1").is_err());
        assert!(parse_release(&release(), "0.1.1").unwrap().is_some());
        assert!(!trusted_asset(&url.replace("v0.1.2/", "v0.1.3/"), "v0.1.2"));
    }

    #[test]
    fn accepts_exactly_512_mib_and_rejects_one_byte_over() {
        let mut data = release();
        let limit = 536_870_912u64;
        data["assets"][0]["size"] = limit.into();
        assert_eq!(parse_release(&data, "0.1.1").unwrap().unwrap().size, limit);
        data["assets"][0]["size"] = (limit + 1).into();
        assert!(parse_release(&data, "0.1.1").is_err());
    }

    #[test]
    fn invalid_release_tags_explain_manual_recovery_without_trusting_the_title() {
        let mut data = release();
        data["tag_name"] = "untagged-82460629a9b5d73acfcd".into();
        data["name"] = "NORYX | Uptime Tools v0.1.3".into();
        let error = parse_release(&data, "0.1.1").unwrap_err();
        assert!(error.to_string().contains("invalid version tag"));
        assert!(error.to_string().contains("Open downloads"));
        data["tag_name"] = "v0.1.3".into();
        data["assets"][0]["browser_download_url"] =
            format!("https://github.com/{REPO}/releases/download/v0.1.3/{ASSET}").into();
        assert_eq!(
            parse_release(&data, "0.1.2").unwrap().unwrap().version,
            "0.1.3"
        );
    }

    #[test]
    fn old_zip_only_release_does_not_offer_a_downgrade() {
        assert!(
            parse_release(
                &json!({"tag_name":"v0.1.0","draft":false,"prerelease":false,"assets":[]}),
                "0.1.1"
            )
            .unwrap()
            .is_none()
        );
        assert!(!trusted_asset(
            &format!("https://github.com/other/project/releases/download/v0.1.2/{ASSET}"),
            "v0.1.2"
        ));
        assert!(!trusted_host(
            &http::Url::parse("http://github.com/").unwrap()
        ));
    }
    #[test]
    fn corrupt_truncated_and_oversized_downloads_are_rejected() {
        let root = std::env::temp_dir().join(format!("noryx-updater-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let data = b"verified bytes";
        let mut release = Release {
            version: "0.1.2".into(),
            url: String::new(),
            digest: crate::save::hash(data),
            size: data.len() as u64,
            notes: String::new(),
            local_file: None,
        };
        for (index, bytes) in [data.as_slice(), b"wrong", b"verified bytes extra"]
            .into_iter()
            .enumerate()
        {
            let path = root.join(format!("{index}.part"));
            let mut file = fs::File::create(&path).unwrap();
            assert_eq!(
                write_download(bytes, &mut file, &release, &|_| {}).is_ok(),
                index == 0
            );
            drop(file);
            fs::remove_file(path).unwrap();
        }
        release.digest = format!("sha256:{}", "0".repeat(64));
        let path = root.join("digest.part");
        let mut file = fs::File::create(&path).unwrap();
        assert!(write_download(data.as_slice(), &mut file, &release, &|_| {}).is_err());
        drop(file);
        fs::remove_file(path).unwrap();
        fs::remove_dir(root).unwrap();
    }
    struct Fragmented<'a> {
        data: std::io::Cursor<&'a [u8]>,
        chunk: usize,
    }
    impl Read for Fragmented<'_> {
        fn read(&mut self, output: &mut [u8]) -> std::io::Result<usize> {
            let limit = output.len().min(self.chunk);
            self.data.read(&mut output[..limit])
        }
    }
    #[test]
    fn fragmented_downloads_reach_eof_without_a_full_block_read_assumption() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(format!("updater-fragments-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        for (index, (size, chunk)) in [(4097, 1), (8193, 3), (33 * 1024 * 1024, 16384)]
            .into_iter()
            .enumerate()
        {
            let data = vec![0x5a; size];
            let release = Release {
                version: "0.1.4".into(),
                url: String::new(),
                digest: crate::save::hash(&data),
                size: size as u64,
                notes: String::new(),
                local_file: None,
            };
            let path = root.join(format!("{index}.part"));
            let mut file = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&path)
                .unwrap();
            let reports = std::cell::Cell::new(0);
            write_download(
                Fragmented {
                    data: std::io::Cursor::new(&data),
                    chunk,
                },
                &mut file,
                &release,
                &|_| reports.set(reports.get() + 1),
            )
            .unwrap();
            drop(file);
            assert_eq!(fs::read(&path).unwrap(), data);
            assert!(reports.get() <= 1 + size / (8 * BLOCK));
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn rollback_restores_exact_backup_and_refuses_external_changes() {
        let root = std::env::temp_dir().join(format!("noryx-rollback-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let target = root.join("app.exe");
        let backup = root.join("backup.exe");
        fs::write(&target, b"new").unwrap();
        fs::write(&backup, b"old").unwrap();
        restore(
            &backup,
            &target,
            &crate::save::hash(b"old"),
            &crate::save::hash(b"new"),
        )
        .unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"old");
        fs::write(&backup, b"old").unwrap();
        fs::write(&target, b"external").unwrap();
        assert!(
            restore(
                &backup,
                &target,
                &crate::save::hash(b"old"),
                &crate::save::hash(b"new")
            )
            .is_err()
        );
        assert_eq!(fs::read(&target).unwrap(), b"external");
        fs::remove_file(backup).unwrap();
        fs::remove_file(target).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
