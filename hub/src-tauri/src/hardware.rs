//! Rilevamento hardware: GPU NVIDIA (nvidia-smi), CPU, RAM, spazio libero sul disco dei dati.
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Gpu {
    pub name: String,
    pub vram_gb: f32,
    pub driver: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Hardware {
    pub os: String,
    pub cpu: String,
    pub cores: usize,
    pub ram_gb: f32,
    pub gpus: Vec<Gpu>,
    pub disk_free_gb: f32,
    /// "cuda" se c'è una GPU NVIDIA con almeno 6 GB, altrimenti "cpu"
    pub engine: String,
}

/// Interpreta `nvidia-smi --query-gpu=name,memory.total,driver_version --format=csv,noheader,nounits`.
pub fn parse_nvidia_smi(out: &str) -> Vec<Gpu> {
    out.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split(',').map(|s| s.trim()).collect();
            if p.len() < 3 || p[0].is_empty() {
                return None;
            }
            let mib: f32 = p[1].parse().ok()?;
            Some(Gpu { name: p[0].to_string(), vram_gb: (mib / 1024.0 * 10.0).round() / 10.0, driver: p[2].to_string() })
        })
        .collect()
}

fn nvidia() -> Vec<Gpu> {
    let mut c = std::process::Command::new("nvidia-smi");
    c.args(["--query-gpu=name,memory.total,driver_version", "--format=csv,noheader,nounits"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c.output().ok().filter(|o| o.status.success()).map(|o| parse_nvidia_smi(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default()
}

pub fn disk_free_gb(path: &Path) -> f32 {
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else { return 0.0 };
    // niente canonicalize: su Windows aggiunge il prefisso \\?\ e il percorso non combacia più con i dischi
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let p = abs.to_string_lossy().to_lowercase().replace('/', "\\");
    let p = p.strip_prefix(r"\\?\").unwrap_or(&p).to_string();
    disks
        .iter()
        .filter(|d| {
            let m = d.mount_point().to_string_lossy().to_lowercase().replace('/', "\\");
            !m.is_empty() && p.starts_with(&m)
        })
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space() as f32 / 1e9)
        .unwrap_or(0.0)
}

pub fn probe(data_dir: &Path) -> Hardware {
    let mut s = sysinfo::System::new().expect("sysinfo");
    s.refresh_memory();
    s.refresh_cpu_all();
    let gpus = nvidia();
    let engine = if gpus.iter().any(|g| g.vram_gb >= 6.0) { "cuda" } else { "cpu" }.to_string();
    Hardware {
        os: sysinfo::System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.to_string()),
        cpu: s.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default(),
        cores: s.cpus().len(),
        ram_gb: (s.total_memory() as f32 / 1e9 * 10.0).round() / 10.0,
        gpus,
        disk_free_gb: disk_free_gb(data_dir),
        engine,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nvidia_smi() {
        let g = parse_nvidia_smi("NVIDIA GeForce RTX 2070 SUPER, 8192, 581.57\n");
        assert_eq!(g, vec![Gpu { name: "NVIDIA GeForce RTX 2070 SUPER".into(), vram_gb: 8.0, driver: "581.57".into() }]);
        assert!(parse_nvidia_smi("").is_empty());
        assert!(parse_nvidia_smi("garbage").is_empty());
    }

    #[test]
    fn disk_free_is_measured_for_existing_and_new_dirs() {
        let t = tempfile::tempdir().unwrap();
        assert!(disk_free_gb(t.path()) > 0.0, "cartella esistente");
        assert!(disk_free_gb(&t.path().join("non/ancora/creata")) > 0.0, "cartella non ancora creata");
        assert!(disk_free_gb(Path::new(".")) > 0.0, "percorso relativo");
    }

    #[test]
    fn probe_runs() {
        let h = probe(Path::new("."));
        assert!(h.cores > 0 && h.ram_gb > 0.0);
    }
}
