//! Manifest di un modulo ALMA (`alma-module.json`): lettura e validazione di sicurezza.
//! Regole: percorsi solo relativi e senza `..`; URL solo https verso host ammessi (loopback solo se richiesto, per i test).
use serde::{Deserialize, Serialize};
use std::path::{Component, Path};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileEntry {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Localized {
    pub it: String,
    pub en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Licenses {
    pub code: String,
    pub weights: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Weights {
    pub dir: String,
    pub files: Vec<FileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaseModel {
    pub repo: String,
    pub revision: String,
    pub license: String,
    pub base_url: String,
    pub dir: String,
    pub files: Vec<FileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub python: String,
    pub cwd: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Requirements {
    pub min_ram_gb: u32,
    pub disk_gb: u32,
    pub python: String,
    /// stima dei byte scaricati/preparati da uv per l'ambiente Python (per la barra di avanzamento)
    #[serde(default)]
    pub env_bytes: u64,
}

/// Immagini del modulo mostrate dal launcher (scaricate e verificate come gli altri file).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Media {
    pub icon: FileEntry,
    pub banner: FileEntry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub id: String,
    pub version: String,
    pub name: Localized,
    pub summary: Localized,
    pub authors: Vec<String>,
    pub credits: Vec<String>,
    pub license: Licenses,
    pub medical_disclaimer: bool,
    pub base_url: String,
    pub code: FileEntry,
    pub weights: Weights,
    pub base_model: BaseModel,
    pub entry: Entry,
    pub requirements: Requirements,
    #[serde(default)]
    pub media: Option<Media>,
    /// sha256 del manifest come pubblicato nel catalogo firmato (non fa parte del file: lo imposta il launcher)
    #[serde(skip)]
    pub source_sha256: String,
}

pub const ALLOWED_HOSTS: &[&str] = &[
    "huggingface.co",
    "cdn-lfs.huggingface.co",
    "cas-bridge.xethub.hf.co",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// Percorso relativo sicuro: niente assoluti, unità, `..`, componenti vuoti.
pub fn safe_rel(p: &str) -> bool {
    if p.is_empty() || p.contains('\\') || p.contains(':') {
        return false;
    }
    Path::new(p).components().all(|c| matches!(c, Component::Normal(_)))
}

/// URL ammesso: https verso host in allowlist; http solo verso loopback e solo se `allow_loopback`.
pub fn allowed_url(u: &str, allow_loopback: bool) -> bool {
    let Ok(url) = url::Url::parse(u) else { return false };
    let host = url.host_str().unwrap_or("");
    let loopback = host == "127.0.0.1" || host == "localhost";
    match url.scheme() {
        "https" => ALLOWED_HOSTS.contains(&host) || (allow_loopback && loopback),
        "http" => allow_loopback && loopback,
        _ => false,
    }
}

fn hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("manifest non valido: {e}"))
    }

    pub fn validate(&self, allow_loopback: bool) -> Result<(), String> {
        if self.schema != 1 {
            return Err(format!("schema {} non supportato", self.schema));
        }
        if !self.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') || self.id.is_empty() {
            return Err("id del modulo non valido".into());
        }
        for u in [&self.base_url, &self.base_model.base_url] {
            if !allowed_url(u, allow_loopback) {
                return Err(format!("URL non ammesso: {u}"));
            }
        }
        for d in [&self.weights.dir, &self.base_model.dir, &self.entry.cwd] {
            if !safe_rel(d) {
                return Err(format!("cartella non sicura: {d}"));
            }
        }
        let media: Vec<&FileEntry> = self.media.iter().flat_map(|m| [&m.icon, &m.banner]).collect();
        for f in &media {
            let ext_ok = f.path.ends_with(".png") || f.path.ends_with(".svg");
            if !ext_ok || f.size > 2_000_000 {
                return Err(format!("immagine del modulo non ammessa: {}", f.path));
            }
        }
        let all = std::iter::once(&self.code).chain(&self.weights.files).chain(&self.base_model.files).chain(media);
        for f in all {
            if !safe_rel(&f.path) {
                return Err(format!("percorso non sicuro: {}", f.path));
            }
            if !hex64(&f.sha256) {
                return Err(format!("sha256 non valido per {}", f.path));
            }
        }
        Ok(())
    }

    pub fn total_bytes(&self) -> u64 {
        self.code.size + self.weights.files.iter().map(|f| f.size).sum::<u64>() + self.base_model.files.iter().map(|f| f.size).sum::<u64>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> String {
        let h = "a".repeat(64);
        format!(
            r#"{{"schema":1,"id":"alma-eeg","version":"2.0.0","name":{{"it":"A","en":"A"}},"summary":{{"it":"s","en":"s"}},
            "authors":["Alessandro Macaluso"],"credits":["Model collaborator"],"license":{{"code":"Apache-2.0","weights":"CC-BY-NC-4.0"}},
            "medical_disclaimer":true,"base_url":"https://huggingface.co/alemc/ALMA-EEG/resolve/main",
            "code":{{"path":"code.zip","sha256":"{h}","size":10}},
            "weights":{{"dir":"weights","files":[{{"path":"signal/ied/config.json","sha256":"{h}","size":5}}]}},
            "base_model":{{"repo":"Qwen/Qwen3-VL-4B-Instruct","revision":"r","license":"Apache-2.0",
              "base_url":"https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct/resolve/r","dir":"base",
              "files":[{{"path":"config.json","sha256":"{h}","size":7}}]}},
            "entry":{{"python":"eegassist.main","cwd":"app"}},"requirements":{{"min_ram_gb":16,"disk_gb":16,"python":"3.12"}}}}"#
        )
    }

    #[test]
    fn parses_and_validates_release_manifest() {
        let m = Manifest::parse(&sample()).unwrap();
        m.validate(false).unwrap();
        assert_eq!(m.total_bytes(), 22);
        assert_eq!(m.authors, vec!["Alessandro Macaluso"]);
    }

    #[test]
    fn rejects_path_traversal_and_absolute() {
        for bad in ["../x", "a/../../b", "/etc/passwd", "C:/x", "a\\b", ""] {
            assert!(!safe_rel(bad), "{bad}");
        }
        assert!(safe_rel("adapters/m1-light/adapter_model.safetensors"));
        let mut m = Manifest::parse(&sample()).unwrap();
        m.weights.files[0].path = "../../evil.dll".into();
        assert!(m.validate(false).is_err());
    }

    #[test]
    fn rejects_foreign_hosts_and_plain_http() {
        assert!(!allowed_url("https://evil.example/x", false));
        assert!(!allowed_url("http://huggingface.co/x", false));
        assert!(!allowed_url("http://127.0.0.1:8000/x", false));
        assert!(allowed_url("http://127.0.0.1:8000/x", true));
        assert!(allowed_url("https://huggingface.co/a/b", false));
        let mut m = Manifest::parse(&sample()).unwrap();
        m.base_url = "https://evil.example/".into();
        assert!(m.validate(false).is_err());
    }

    #[test]
    fn rejects_bad_hash_and_id() {
        let mut m = Manifest::parse(&sample()).unwrap();
        m.code.sha256 = "xyz".into();
        assert!(m.validate(false).is_err());
        let mut m = Manifest::parse(&sample()).unwrap();
        m.id = "../x".into();
        assert!(m.validate(false).is_err());
    }
}
