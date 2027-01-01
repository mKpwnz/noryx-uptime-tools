//! Bounded JSON transport to a private SDK runner child. No game UI, Steam or network listener.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

/// Bounded, local list commands. Keep temporary output and configuration in the
/// caller's fresh job directory, with no inherited stdin or console window.
pub fn query(cmd: &mut Command, work: &Path) -> Result<Vec<u8>> {
    crate::save::regular_path(Path::new(cmd.get_program()))?;
    let output = work.join("query.out");
    let errors = work.join("query.err");
    cmd.current_dir(work)
        .env("APPDATA", work)
        .env("XDG_DATA_HOME", work)
        .env("XDG_CONFIG_HOME", work)
        .stdin(Stdio::null())
        .stdout(fs::File::create(&output)?)
        .stderr(fs::File::create(&errors)?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd.spawn()?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                let detail = crate::save::bounded_read(&errors, 1024 * 1024)?;
                anyhow::bail!(
                    "Uptime rejected the query: {}",
                    String::from_utf8_lossy(&detail)
                        .chars()
                        .take(900)
                        .collect::<String>()
                );
            }
            return crate::save::bounded_read(&output, 8 * 1024 * 1024);
        }
        if start.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("Uptime timed out reading the catalog");
        }
        thread::sleep(Duration::from_millis(20));
    }
}

pub struct Session {
    child: Child,
    input: ChildStdin,
    output: Receiver<Result<Value, String>>,
    pub hello: Value,
    protocol: u64,
    host_token: Option<String>,
}

fn receive(
    mut output: impl Read + Send + 'static,
    sender: mpsc::SyncSender<Result<Value, String>>,
) {
    for _ in 0..8192 {
        let frame = (|| -> Result<Value> {
            let mut header = [0u8; 5];
            output.read_exact(&mut header)?;
            ensure!(
                header[0] == 0,
                "Unsupported native frame flags; expected uncompressed JSON"
            );
            let size = u32::from_le_bytes(header[1..].try_into()?) as usize;
            ensure!(
                size > 0 && size <= 16 * 1024 * 1024,
                "Native frame exceeds limit"
            );
            let mut body = vec![0; size];
            output.read_exact(&mut body)?;
            Ok(serde_json::from_slice(&body)?)
        })();
        let failed = frame.is_err();
        if sender
            .send(frame.map_err(|error| error.to_string()))
            .is_err()
            || failed
        {
            break;
        }
    }
}

// The server can load a world and several mod packs before the protocol banner.
// Read only new bytes, retaining a short overlap for split announcements.
fn wait_for_protocol(
    mut log: impl Read,
    timeout: Duration,
    progress: crate::progress::Reporter<'_>,
    mut check_runner: impl FnMut() -> Result<()>,
) -> Result<u64> {
    let started = Instant::now();
    let mut previous = None;
    let mut buffer = [0u8; 8192];
    let mut pending = 0;
    const PREFIX: &[u8] = b"proto v";
    loop {
        check_runner()?;
        let elapsed = started.elapsed();
        ensure!(
            elapsed < timeout,
            "Uptime did not finish starting within {} seconds. Check that the installed runner supports this snapshot and its mods, then retry.",
            timeout.as_secs()
        );
        if previous != Some(elapsed.as_secs()) {
            previous = Some(elapsed.as_secs());
            progress(&format!(
                "Waiting for the Uptime runner to start · {} s / {} s",
                elapsed.as_secs(),
                timeout.as_secs()
            ));
        }
        let count = log.read(&mut buffer[pending..])?;
        if count == 0 {
            thread::sleep(Duration::from_millis(50).min(timeout.saturating_sub(elapsed)));
            continue;
        }
        let len = pending + count;
        let bytes = &buffer[..len];
        for (i, prefix) in bytes.windows(PREFIX.len()).enumerate() {
            if prefix != PREFIX {
                continue;
            }
            let rest = &bytes[i + PREFIX.len()..];
            let digits = rest.iter().take_while(|c| c.is_ascii_digit()).count();
            if digits > 0 && rest.get(digits) == Some(&b')') {
                return std::str::from_utf8(&rest[..digits])?
                    .parse::<u64>()
                    .context("Invalid Uptime protocol number");
            }
        }
        pending = len.min(32);
        buffer.copy_within(len - pending..len, 0);
    }
}

impl Session {
    pub fn start(game: &Path, work: &Path) -> Result<Self> {
        Self::launch(game, work, None, &|_| {})
    }

    pub fn profile(
        game: &Path,
        work: &Path,
        mods: &Path,
        scenario: &str,
        pack: &str,
    ) -> Result<Self> {
        Self::profile_with_progress(game, work, mods, scenario, pack, &|_| {})
    }

    pub fn profile_with_progress(
        game: &Path,
        work: &Path,
        mods: &Path,
        scenario: &str,
        pack: &str,
        progress: crate::progress::Reporter<'_>,
    ) -> Result<Self> {
        Self::launch(game, work, Some((mods, scenario, pack)), progress)
    }

    fn launch(
        game: &Path,
        work: &Path,
        profile: Option<(&Path, &str, &str)>,
        progress: crate::progress::Reporter<'_>,
    ) -> Result<Self> {
        let executable = crate::platform::runner(game);
        crate::save::regular_path(&executable)?;
        fs::create_dir_all(work.join("appdata"))?;
        let log = work.join("runner.log");
        let mut command = Command::new(executable);
        command
            .arg("--stdio")
            .current_dir(work)
            .env("APPDATA", work.join("appdata"))
            .env("XDG_DATA_HOME", work.join("appdata"))
            .env("XDG_CONFIG_HOME", work.join("appdata/config"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(&log)?);
        let host_token = profile.map(|_| uuid::Uuid::new_v4().to_string());
        if let Some((mods, scenario, pack)) = profile {
            command
                .args([
                    "--server",
                    "--scenario",
                    scenario,
                    "--autosave-secs",
                    "0",
                    "--mp-mode",
                    "solo",
                ])
                .arg("--world")
                .arg(work.join("bootstrap.save"))
                .arg("--host-token")
                .arg(host_token.as_deref().context("Profile token missing")?);
            if !pack.is_empty() {
                command
                    .arg("--mods-dir")
                    .arg(mods)
                    .arg("--enable-mods")
                    .arg(pack);
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command
            .spawn()
            .context("Cannot start the installed SDK runner")?;
        let input = child.stdin.take().context("Native stdin missing")?;
        let output = child.stdout.take().context("Native stdout missing")?;
        let (sender, receiver) = mpsc::sync_channel(8);
        thread::spawn(move || receive(output, sender));
        let mut session = Self {
            child,
            input,
            output: receiver,
            hello: Value::Null,
            protocol: 0,
            host_token,
        };
        let timeout = Duration::from_secs(if profile.is_some() { 90 } else { 30 });
        session.protocol = wait_for_protocol(
            fs::File::open(log).context("Cannot read the Uptime startup log")?,
            timeout,
            progress,
            || {
                if let Some(status) = session.child.try_wait()? {
                    anyhow::bail!(
                        "Uptime runner stopped during startup ({status}). Check the installed game version and required mods."
                    );
                }
                Ok(())
            },
        )?;
        Ok(session)
    }

    pub fn boot(&mut self, overrides: Value, seed: u64) -> Result<Value> {
        self.boot_scenario("sandbox", overrides, seed)
    }
    pub fn boot_scenario(&mut self, scenario: &str, overrides: Value, seed: u64) -> Result<Value> {
        ensure!(
            scenario.len() <= 128 && !scenario.is_empty(),
            "Invalid native scenario ID"
        );
        let mut hello = json!({"Hello":{"protocol_version":self.protocol,"scenario_id":scenario,"seed":seed,
            "encoding":"json","multichannel":false,"compression":false,"overrides":overrides,"packs":[]}});
        if let Some(token) = &self.host_token {
            hello["Hello"]["host_token"] = token.clone().into();
        }
        self.send(hello)?;
        self.hello = self.take("HelloOk")?;
        self.send(json!({"Catalog":{}}))?;
        Ok(self.take("Catalog")?["catalog"].clone())
    }

    pub fn send(&mut self, value: Value) -> Result<()> {
        let bytes = serde_json::to_vec(&value)?;
        ensure!(bytes.len() <= 1024 * 1024, "Native request exceeds limit");
        self.input.write_all(&[0])?;
        self.input.write_all(&(bytes.len() as u32).to_le_bytes())?;
        self.input.write_all(&bytes)?;
        self.input.flush()?;
        Ok(())
    }

    pub fn take(&self, key: &str) -> Result<Value> {
        let deadline = Instant::now() + Duration::from_secs(30);
        for _ in 0..256 {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .context("Native request timed out")?;
            let value = self
                .output
                .recv_timeout(remaining)
                .context("Native runner did not reply")?
                .map_err(anyhow::Error::msg)?;
            ensure!(
                value.get("Error").is_none() && value.get("Rejected").is_none(),
                "Native runner rejected the request: {value}"
            );
            if let Some(result) = value.get(key) {
                return Ok(result.clone());
            }
        }
        anyhow::bail!("Native reply {key} not found within frame limit")
    }

    pub(crate) fn write_sample(&mut self, path: &Path) -> Result<()> {
        ensure!(!path.exists(), "Never overwrite an existing native save");
        self.send(json!({"Save":{"path":path,"marker":null}}))?;
        self.take("Saved")?;
        Ok(())
    }
    pub fn save(&mut self, path: &Path) -> Result<()> {
        self.write_sample(path)?;
        let saved = crate::save::read(path)?;
        ensure!(
            self.hello["save_version"].as_u64() == Some(u64::from(saved.raw[4])),
            "Uptime reported a different save version. No snapshot was published."
        );
        Ok(())
    }

    pub fn reload_and_save(&mut self, source: &Path, output: &Path) -> Result<()> {
        self.send(json!({"Load":{"path":source}}))?;
        self.save(output)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Only this private child is terminated; no live game process is enumerated or touched.
        if self.child.try_wait().ok().flatten().is_none() {
            drop(self.child.kill());
        }
        drop(self.child.wait());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_runner_banner_is_read_across_writes() -> Result<()> {
        use std::cell::RefCell;
        let root = tempfile::tempdir()?;
        let path = root.path().join("startup.log");
        let mut writer = fs::File::create(&path)?;
        writer.write_all(&[0xff; 9000])?;
        writer.write_all(b"runner (proto v1")?;
        let elapsed = Instant::now();
        let notices = RefCell::new(Vec::new());
        let mut sent = false;
        let version = wait_for_protocol(
            fs::File::open(path)?,
            Duration::from_secs(8),
            &|msg| notices.borrow_mut().push(msg.to_string()),
            || {
                if !sent && elapsed.elapsed() >= Duration::from_millis(2150) {
                    writer.write_all(b"23)\n")?;
                    sent = true;
                }
                Ok(())
            },
        )?;
        assert_eq!(version, 123);
        assert!(sent && notices.borrow().len() >= 3);
        Ok(())
    }

    #[test]
    fn runner_banner_failures_are_distinct() {
        let missing = wait_for_protocol(
            &b"bad (proto v7x)"[..],
            Duration::from_millis(60),
            &|_| {},
            || Ok(()),
        )
        .unwrap_err();
        assert!(missing.to_string().contains("did not finish"));
        let exited = wait_for_protocol(std::io::empty(), Duration::from_secs(30), &|_| {}, || {
            anyhow::bail!("runner stopped")
        })
        .unwrap_err();
        assert_eq!(exited.to_string(), "runner stopped");
    }

    #[test]
    fn reader_rejects_unsupported_or_oversized_frames_before_payload_allocation() {
        for header in [[128, 1, 0, 0, 0], [0, 255, 255, 255, 255]] {
            let (sender, receiver) = mpsc::sync_channel(1);
            receive(std::io::Cursor::new(header), sender);
            assert!(receiver.recv().unwrap().is_err());
        }
    }
}
