//! Download riprendibili e verificati: file `.part` + header `Range`, sha256 al termine, annullamento cooperativo.
use crate::manifest::FileEntry;
use futures_util::StreamExt;
use reqwest::header::{CONTENT_RANGE, RANGE};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Debug, thiserror::Error)]
pub enum DlError {
    #[error("download annullato")]
    Cancelled,
    #[error("impronta sha256 diversa per {0}: file scartato")]
    HashMismatch(String),
    #[error("dimensione inattesa per {0}")]
    SizeMismatch(String),
    #[error("errore di rete: {0}")]
    Http(String),
    #[error("errore su disco: {0}")]
    Io(#[from] std::io::Error),
}

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent("ALMA-Hub/1.0")
        .https_only(false) // gli URL sono già filtrati dal manifest (https + allowlist; http solo loopback nei test)
        .redirect(reqwest::redirect::Policy::limited(5))
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .expect("client http")
}

pub async fn sha256_file(p: &Path) -> std::io::Result<String> {
    let mut f = tokio::fs::File::open(p).await?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

/// Il file finale esiste, ha la dimensione giusta e l'impronta giusta.
pub async fn is_complete(dest: &Path, e: &FileEntry) -> bool {
    match tokio::fs::metadata(dest).await {
        Ok(m) if m.len() == e.size => sha256_file(dest).await.map(|h| h == e.sha256).unwrap_or(false),
        _ => false,
    }
}

fn part_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

/// Scarica `url` in `dest` verificando `e`; `on_bytes(n)` riceve i byte nuovi man mano. Riprende da `dest.part`.
pub async fn fetch(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    e: &FileEntry,
    cancel: &AtomicBool,
    on_bytes: &(dyn Fn(u64) + Send + Sync),
) -> Result<(), DlError> {
    if is_complete(dest, e).await {
        on_bytes(e.size);
        return Ok(());
    }
    if let Some(dir) = dest.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    let part = part_path(dest);
    let mut start = tokio::fs::metadata(&part).await.map(|m| m.len()).unwrap_or(0);
    if start > e.size {
        tokio::fs::remove_file(&part).await?;
        start = 0;
    }
    if start < e.size {
        let mut req = client.get(url);
        if start > 0 {
            req = req.header(RANGE, format!("bytes={start}-"));
        }
        let resp = req.send().await.map_err(|x| DlError::Http(x.to_string()))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(DlError::Http(format!("{status} per {}", e.path)));
        }
        let resumed = status.as_u16() == 206 && resp.headers().get(CONTENT_RANGE).is_some();
        if start > 0 && !resumed {
            start = 0; // il server non supporta la ripresa: si riparte da capo
        }
        let mut f = tokio::fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part).await?;
        on_bytes(start);
        let mut got = start;
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            if cancel.load(Ordering::Relaxed) {
                f.flush().await?;
                return Err(DlError::Cancelled);
            }
            let chunk = chunk.map_err(|x| DlError::Http(x.to_string()))?;
            got += chunk.len() as u64;
            if got > e.size {
                drop(f);
                tokio::fs::remove_file(&part).await.ok();
                return Err(DlError::SizeMismatch(e.path.clone()));
            }
            f.write_all(&chunk).await?;
            on_bytes(chunk.len() as u64);
        }
        f.flush().await?;
    }
    let len = tokio::fs::metadata(&part).await?.len();
    if len != e.size {
        return Err(DlError::SizeMismatch(e.path.clone()));
    }
    if sha256_file(&part).await? != e.sha256 {
        tokio::fs::remove_file(&part).await.ok();
        return Err(DlError::HashMismatch(e.path.clone()));
    }
    tokio::fs::rename(&part, dest).await?;
    Ok(())
}

/// Come `fetch`, con un secondo tentativo da zero se l'impronta o la rete falliscono (mai se annullato).
pub async fn fetch_retry(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    e: &FileEntry,
    cancel: &AtomicBool,
    on_bytes: &(dyn Fn(u64) + Send + Sync),
) -> Result<(), DlError> {
    match fetch(client, url, dest, e, cancel, on_bytes).await {
        Err(DlError::Cancelled) => Err(DlError::Cancelled),
        Err(_) => fetch(client, url, dest, e, cancel, on_bytes).await,
        ok => ok,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;
    use std::sync::Arc;

    /// Server locale che serve `data` e rispetta `Range: bytes=N-` (se `ranges`).
    fn serve(data: Vec<u8>, ranges: bool) -> String {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        std::thread::spawn(move || {
            for req in server.incoming_requests() {
                let start = req
                    .headers()
                    .iter()
                    .find(|h| h.field.equiv("Range"))
                    .and_then(|h| h.value.as_str().strip_prefix("bytes=").map(|s| s.trim_end_matches('-').parse::<usize>().unwrap()))
                    .filter(|_| ranges);
                let resp = match start {
                    Some(s) => tiny_http::Response::from_data(data[s..].to_vec()).with_status_code(206).with_header(
                        tiny_http::Header::from_bytes("Content-Range", format!("bytes {}-{}/{}", s, data.len() - 1, data.len())).unwrap(),
                    ),
                    None => tiny_http::Response::from_data(data.clone()),
                };
                req.respond(resp).ok();
            }
        });
        format!("http://127.0.0.1:{port}/f")
    }

    fn entry(data: &[u8]) -> FileEntry {
        FileEntry { path: "f".into(), sha256: hex::encode(Sha256::digest(data)), size: data.len() as u64 }
    }

    fn data() -> Vec<u8> {
        (0..300_000u32).flat_map(|i| i.to_le_bytes()).collect()
    }

    #[tokio::test]
    async fn downloads_and_verifies() {
        let d = data();
        let url = serve(d.clone(), true);
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("a/b.bin");
        let n = Arc::new(AtomicU64::new(0));
        let n2 = n.clone();
        fetch(&client(), &url, &dest, &entry(&d), &AtomicBool::new(false), &move |b| {
            n2.fetch_add(b, Ordering::Relaxed);
        })
        .await
        .unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), d);
        assert_eq!(n.load(Ordering::Relaxed), d.len() as u64);
        assert!(!part_path(&dest).exists());
    }

    #[tokio::test]
    async fn resumes_from_part_file() {
        let d = data();
        let url = serve(d.clone(), true);
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("b.bin");
        std::fs::write(part_path(&dest), &d[..500_000]).unwrap();
        let n = Arc::new(AtomicU64::new(0));
        let n2 = n.clone();
        fetch(&client(), &url, &dest, &entry(&d), &AtomicBool::new(false), &move |b| {
            n2.fetch_add(b, Ordering::Relaxed);
        })
        .await
        .unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), d);
        assert_eq!(n.load(Ordering::Relaxed), d.len() as u64); // 500000 già presenti + resto
    }

    #[tokio::test]
    async fn restarts_when_server_ignores_range() {
        let d = data();
        let url = serve(d.clone(), false);
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("c.bin");
        std::fs::write(part_path(&dest), &d[..1000]).unwrap();
        fetch(&client(), &url, &dest, &entry(&d), &AtomicBool::new(false), &|_| {}).await.unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), d);
    }

    #[tokio::test]
    async fn rejects_wrong_hash_and_removes_part() {
        let d = data();
        let url = serve(d.clone(), true);
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("d.bin");
        let mut e = entry(&d);
        e.sha256 = "0".repeat(64);
        let r = fetch_retry(&client(), &url, &dest, &e, &AtomicBool::new(false), &|_| {}).await;
        assert!(matches!(r, Err(DlError::HashMismatch(_))));
        assert!(!dest.exists() && !part_path(&dest).exists());
    }

    #[tokio::test]
    async fn cancel_keeps_part_for_resume() {
        let d = data();
        let url = serve(d.clone(), true);
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("e.bin");
        let r = fetch(&client(), &url, &dest, &entry(&d), &AtomicBool::new(true), &|_| {}).await;
        assert!(matches!(r, Err(DlError::Cancelled)));
        assert!(!dest.exists());
    }

    #[tokio::test]
    async fn skips_complete_file() {
        let d = data();
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("f.bin");
        std::fs::write(&dest, &d).unwrap();
        // URL irraggiungibile: non deve nemmeno provarci
        fetch(&client(), "http://127.0.0.1:9/none", &dest, &entry(&d), &AtomicBool::new(false), &|_| {}).await.unwrap();
    }
}
