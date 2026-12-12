//! Read-only Workshop metadata lookup with a bounded, separate preview cache.
use crate::{
    packs::Pack,
    save::{bounded_read, regular_path},
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

const MAX_IMAGE: u64 = 2 * 1024 * 1024;

pub fn cache_directory() -> Option<PathBuf> {
    crate::platform::cache_home().map(|base| base.join("NORYX/SavegameToolbox/workshop"))
}

pub(crate) fn workshop_id(pack: &Pack) -> Option<u64> {
    for path in std::iter::once(&pack.path)
        .chain(pack.aliases.iter())
        .take(9)
    {
        if let Ok(bytes) = bounded_read(&path.join("uptime-package.json"), 65536)
            && let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes)
            && let Some(id) = json["workshop_id"].as_u64().filter(|id| *id > 0)
        {
            return Some(id);
        }
        if path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name == "4813880")
            && let Some(id) = path
                .file_name()
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|id| *id > 0)
        {
            return Some(id);
        }
    }
    None
}

fn image_bytes(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, b'P', b'N', b'G', 13, 10, 26, 10])
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || bytes.starts_with(b"GIF8")
}

fn preview_url(value: &str) -> bool {
    let Ok(url) = http::Url::parse(value) else {
        return false;
    };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none_or(|port| port == 443)
        && url.host_str().is_some_and(|host| {
            host.ends_with(".steamusercontent.com")
                || host.ends_with(".steamstatic.com")
                || host == "steamuserimages-a.akamaihd.net"
        })
}

pub fn resolve(packs: &[Pack], cache: &Path) -> Result<BTreeMap<String, PathBuf>> {
    ensure!(packs.len() <= 1024, "Too many avatar candidates");
    fs::create_dir_all(cache)?;
    regular_path(cache)?;
    let mut result = BTreeMap::new();
    let mut pending = BTreeMap::new();
    for pack in packs.iter().take(1024) {
        let Some(id) = workshop_id(pack) else {
            continue;
        };
        let file = cache.join(format!("{id}.image"));
        let cached = bounded_read(&file, MAX_IMAGE).is_ok_and(|bytes| image_bytes(&bytes));
        let fresh = fs::metadata(&file)
            .ok()
            .and_then(|metadata| metadata.modified().ok())
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age < Duration::from_secs(86400));
        if cached {
            result.insert(pack.manifest.id.clone(), file);
        }
        if !(cached && fresh) && pending.len() < 128 {
            pending.insert(id, pack.manifest.id.clone());
        }
    }
    if pending.is_empty() {
        return Ok(result);
    }
    let client = http::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(6))
        .redirect(http::redirect::Policy::none())
        .user_agent(concat!("NORYX-Uptime-Tools/", env!("CARGO_PKG_VERSION")))
        .build();
    let Ok(client) = client else {
        return Ok(result);
    };
    let mut fields = vec![("itemcount".to_owned(), pending.len().to_string())];
    for (index, id) in pending.keys().enumerate() {
        fields.push((format!("publishedfileids[{index}]"), id.to_string()));
    }
    let details = (|| -> Result<Vec<serde_json::Value>> {
        let response = client
            .post("https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/")
            .form(&fields)
            .send()?
            .error_for_status()?;
        let mut body = Vec::new();
        response.take(1024 * 1024 + 1).read_to_end(&mut body)?;
        ensure!(body.len() <= 1024 * 1024, "Workshop response too large");
        let metadata: serde_json::Value = serde_json::from_slice(&body)?;
        let entries = metadata["response"]["publishedfiledetails"]
            .as_array()
            .context("No Workshop details")?;
        ensure!(entries.len() <= 128, "Too many Workshop details");
        Ok(entries.clone())
    })();
    let Ok(entries) = details else {
        return Ok(result);
    };
    for item in entries {
        let Some(id) = item["publishedfileid"]
            .as_str()
            .and_then(|value| value.parse::<u64>().ok())
        else {
            continue;
        };
        let Some(package) = pending.get(&id) else {
            continue;
        };
        let Some(url) = item["preview_url"].as_str().filter(|url| preview_url(url)) else {
            continue;
        };
        if item["result"].as_u64() != Some(1) || item["consumer_app_id"].as_u64() != Some(4813880) {
            continue;
        }
        if let Ok(path) = download(&client, cache, id, url) {
            result.insert(package.clone(), path);
        }
    }
    Ok(result)
}

fn download(client: &http::blocking::Client, cache: &Path, id: u64, url: &str) -> Result<PathBuf> {
    let response = client.get(url).send()?.error_for_status()?;
    ensure!(
        response
            .content_length()
            .is_none_or(|size| size <= MAX_IMAGE),
        "Avatar too large"
    );
    let mut bytes = Vec::new();
    response.take(MAX_IMAGE + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_IMAGE && image_bytes(&bytes),
        "Unsupported avatar image"
    );
    let path = cache.join(format!("{id}.image"));
    ensure!(!path.is_symlink(), "Avatar cache entry must not be a link");
    fs::write(&path, bytes)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_hosts_and_payloads_are_limited() {
        assert!(preview_url(
            "https://images.steamusercontent.com/ugc/123/avatar.png"
        ));
        assert!(!preview_url(
            "https://images.steamusercontent.com.evil.example/a"
        ));
        assert!(!preview_url("http://images.steamusercontent.com/a"));
        assert!(!preview_url("https://user@images.steamusercontent.com/a"));
        assert!(!image_bytes(b"<html>not an avatar</html>"));
        assert!(image_bytes(&[0xFF, 0xD8, 0xFF, 0]));
    }
}
