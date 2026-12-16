//! Installazione di un modulo: cartelle, estrazione sicura del codice, ambiente Python isolato con uv (da lockfile).
use std::path::{Path, PathBuf};

/// Cartelle di un modulo dentro la cartella dati dell'Hub.
#[derive(Debug, Clone)]
pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    pub fn new(data_dir: &Path, id: &str) -> Self {
        Self { root: data_dir.join("modules").join(id) }
    }
    pub fn code(&self) -> PathBuf {
        self.root.join("code")
    }
    pub fn env(&self) -> PathBuf {
        self.root.join("env")
    }
    pub fn weights(&self) -> PathBuf {
        self.root.join("weights")
    }
    pub fn base(&self) -> PathBuf {
        self.root.join("base")
    }
    pub fn downloads(&self) -> PathBuf {
        self.root.join("downloads")
    }
    pub fn marker(&self) -> PathBuf {
        self.root.join("installed.json")
    }
    pub fn python(&self) -> PathBuf {
        if cfg!(windows) {
            self.env().join("Scripts").join("pythonw.exe")
        } else {
            self.env().join("bin").join("python")
        }
    }
}

/// Byte occupati da una cartella (ricorsivo, ignora errori di accesso). Usato per stimare l'avanzamento di uv.
pub fn dir_bytes(p: &Path) -> u64 {
    let mut tot = 0;
    let mut stack = vec![p.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            match e.file_type() {
                Ok(ft) if ft.is_dir() => stack.push(e.path()),
                Ok(ft) if ft.is_file() => tot += e.metadata().map(|m| m.len()).unwrap_or(0),
                _ => {}
            }
        }
    }
    tot
}

/// Vero se il PID registrato all'avvio del modulo appartiene a un processo ancora vivo (altrimenti pulisce il file).
pub fn pid_alive(layout: &Layout) -> bool {
    let f = layout.root.join("running.pid");
    let Some(pid) = std::fs::read_to_string(&f).ok().and_then(|t| t.trim().parse::<u32>().ok()) else { return false };
    let Ok(mut sys) = sysinfo::System::new() else { return false };
    let p = sysinfo::Pid::from_u32(pid);
    sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[p]), true);
    let alive = sys.process(p).map(|pr| pr.name().to_string_lossy().to_lowercase().contains("python")).unwrap_or(false);
    if !alive {
        std::fs::remove_file(&f).ok();
    }
    alive
}

/// Rimuove un modulo installato: solo la sua cartella `<dati>/modules/<id>` (mai fuori da essa).
pub fn uninstall(layout: &Layout, data_dir: &Path) -> Result<(), String> {
    let modules = data_dir.join("modules");
    let id_ok = layout.root.parent() == Some(modules.as_path())
        && layout.root.file_name().and_then(|n| n.to_str()).map(|n| crate::manifest::safe_rel(n) && !n.contains('/')).unwrap_or(false);
    if !id_ok {
        return Err("percorso del modulo non valido".into());
    }
    if layout.root.exists() {
        std::fs::remove_dir_all(&layout.root).map_err(|e| format!("disinstallazione non riuscita: {e}"))?;
    }
    Ok(())
}

/// Estrae lo zip in `dest` (svuotata prima). Rifiuta voci con percorsi non sicuri (zip-slip).
pub fn extract_zip(zip_path: &Path, dest: &Path) -> Result<usize, String> {
    let f = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    for i in 0..z.len() {
        let e = z.by_index(i).map_err(|e| e.to_string())?;
        let name = e.name().map_err(|e| e.to_string())?.into_owned();
        if e.enclosed_name().is_none() || !crate::manifest::safe_rel(name.trim_end_matches('/')) {
            return Err(format!("voce non sicura nello zip: {name}"));
        }
    }
    if dest.exists() {
        std::fs::remove_dir_all(dest).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let n = z.len();
    for i in 0..n {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let rel = e.enclosed_name().ok_or("voce non sicura")?;
        let out = dest.join(rel);
        if e.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut w = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut e, &mut w).map_err(|e| e.to_string())?;
    }
    Ok(n)
}

/// Argomenti e variabili per `uv sync`: ambiente del modulo da lockfile, Python gestito da uv, cache nella cartella dati.
pub fn uv_sync_command(uv: &Path, layout: &Layout, data_dir: &Path, project_subdir: &str, python: &str) -> tokio::process::Command {
    let mut c = tokio::process::Command::new(uv);
    c.args(["sync", "--frozen", "--no-dev", "--python", python, "--project"])
        .arg(layout.code().join(project_subdir))
        .env("UV_PROJECT_ENVIRONMENT", layout.env())
        .env("UV_PYTHON_INSTALL_DIR", data_dir.join("python"))
        .env("UV_CACHE_DIR", data_dir.join("cache").join("uv"))
        .env("UV_PYTHON_PREFERENCE", "only-managed")
        .env("UV_NO_PROGRESS", "1")
        .env("UV_CONCURRENT_DOWNLOADS", "8");
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip(p: &Path, entries: &[(&str, &[u8])]) {
        let f = std::fs::File::create(p).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let o: zip::write::SimpleFileOptions = Default::default();
        for (n, d) in entries {
            z.start_file(*n, o).unwrap();
            z.write_all(d).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn dir_bytes_counts_nested_files() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("a/b")).unwrap();
        std::fs::write(t.path().join("a/x"), [0u8; 10]).unwrap();
        std::fs::write(t.path().join("a/b/y"), [0u8; 5]).unwrap();
        assert_eq!(dir_bytes(t.path()), 15);
        assert_eq!(dir_bytes(&t.path().join("manca")), 0);
    }

    #[test]
    fn uninstall_removes_only_the_module_folder() {
        let t = tempfile::tempdir().unwrap();
        let l = Layout::new(t.path(), "alma-eeg");
        std::fs::create_dir_all(l.weights()).unwrap();
        std::fs::write(l.marker(), "{}").unwrap();
        let other = Layout::new(t.path(), "altro");
        std::fs::create_dir_all(other.code()).unwrap();
        std::fs::create_dir_all(t.path().join("cache")).unwrap();
        uninstall(&l, t.path()).unwrap();
        assert!(!l.root.exists() && other.code().exists() && t.path().join("cache").exists());
        let evil = Layout { root: t.path().to_path_buf() };
        assert!(uninstall(&evil, t.path()).is_err());
        assert!(t.path().exists());
    }

    #[test]
    fn pid_file_of_dead_process_is_cleared() {
        let t = tempfile::tempdir().unwrap();
        let l = Layout::new(t.path(), "m");
        std::fs::create_dir_all(&l.root).unwrap();
        std::fs::write(l.root.join("running.pid"), "4000000000").unwrap();
        assert!(!pid_alive(&l));
        assert!(!l.root.join("running.pid").exists());
        assert!(!pid_alive(&l));
    }

    #[test]
    fn extracts_nested_files() {
        let t = tempfile::tempdir().unwrap();
        let zp = t.path().join("c.zip");
        make_zip(&zp, &[("app/eegassist/main.py", b"x"), ("LICENSE", b"y")]);
        let dest = t.path().join("code");
        std::fs::create_dir_all(dest.join("old")).unwrap();
        assert_eq!(extract_zip(&zp, &dest).unwrap(), 2);
        assert_eq!(std::fs::read(dest.join("app/eegassist/main.py")).unwrap(), b"x");
        assert!(!dest.join("old").exists());
    }

    #[test]
    fn refuses_zip_slip() {
        let t = tempfile::tempdir().unwrap();
        let zp = t.path().join("evil.zip");
        make_zip(&zp, &[("ok.txt", b"1"), ("../../evil.txt", b"2")]);
        let dest = t.path().join("code");
        assert!(extract_zip(&zp, &dest).is_err());
        assert!(!t.path().join("evil.txt").exists() && !dest.exists());
    }

    #[test]
    fn uv_command_is_isolated() {
        let l = Layout::new(Path::new("D:/data"), "alma-eeg");
        let c = uv_sync_command(Path::new("uv.exe"), &l, Path::new("D:/data"), "app", "3.12");
        let args: Vec<String> = c.as_std().get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert!(args.contains(&"--frozen".to_string()) && args.contains(&"--no-dev".to_string()));
        let envs: Vec<(String, String)> = c
            .as_std()
            .get_envs()
            .map(|(k, v)| (k.to_string_lossy().into_owned(), v.map(|v| v.to_string_lossy().into_owned()).unwrap_or_default()))
            .collect();
        assert!(envs.iter().any(|(k, v)| k == "UV_PYTHON_PREFERENCE" && v == "only-managed"));
        assert!(envs.iter().any(|(k, v)| k == "UV_PROJECT_ENVIRONMENT" && v.ends_with("env")));
    }
}
