pub mod catalog;
pub mod download;
pub mod hardware;
pub mod install;
pub mod manifest;

use manifest::{FileEntry, Manifest};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

/// Catalogo ufficiale firmato dei moduli ALMA (firma in `catalog.json.sig`). `ALMA_HUB_MIRROR` = mirror locale per le prove.
const CATALOG_URL: &str = "https://huggingface.co/alemc/ALMA-catalog/resolve/main/catalog.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub data_dir: PathBuf,
    pub lang: String,
    pub theme: String,
    pub first_run_done: bool,
}

#[derive(Default)]
pub struct Hub {
    cancel: Arc<AtomicBool>,
    installing: AtomicBool,
    children: Mutex<HashMap<String, std::process::Child>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "event", content = "data")]
pub enum InstallEvent {
    Phase { name: String },
    Progress { done: u64, total: u64, bps: f64, file: String },
    EnvProgress { done: u64, total: u64 },
    Log { line: String },
    Done,
    Error { message: String },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleInfo {
    manifest: Manifest,
    installed_version: Option<String>,
    update_available: bool,
    running: bool,
    total_bytes: u64,
}

fn mirror() -> Option<String> {
    std::env::var("ALMA_HUB_MIRROR").ok().filter(|s| !s.is_empty())
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_config_dir().map_err(|e| e.to_string())?.join("settings.json"))
}

fn load_settings(app: &AppHandle) -> Settings {
    let default = Settings {
        data_dir: app.path().app_local_data_dir().unwrap_or_else(|_| PathBuf::from("ALMA")),
        lang: "it".into(),
        theme: "system".into(),
        first_run_done: false,
    };
    settings_path(app)
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(default)
}

#[tauri::command]
fn get_settings(app: AppHandle) -> Settings {
    load_settings(&app)
}

#[tauri::command]
fn set_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    if !settings.data_dir.is_absolute() {
        return Err("la cartella dati deve essere un percorso assoluto".into());
    }
    if !["it", "en"].contains(&settings.lang.as_str()) || !["system", "light", "dark"].contains(&settings.theme.as_str()) {
        return Err("impostazioni non valide".into());
    }
    let p = settings_path(&app)?;
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(p, serde_json::to_string_pretty(&settings).unwrap()).map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_hardware(app: AppHandle) -> hardware::Hardware {
    let d = load_settings(&app).data_dir;
    std::fs::create_dir_all(&d).ok();
    tauri::async_runtime::spawn_blocking(move || hardware::probe(&d)).await.expect("probe")
}

#[tauri::command]
fn disk_free(path: String) -> f32 {
    hardware::disk_free_gb(std::path::Path::new(&path))
}

async fn get_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let r = client.get(url).send().await.map_err(|e| format!("catalogo non raggiungibile: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("catalogo non disponibile ({}): {url}", r.status()));
    }
    Ok(r.bytes().await.map_err(|e| e.to_string())?.to_vec())
}

/// Catalogo firmato -> manifest di tutti i moduli, ciascuno verificato con lo sha256 del catalogo.
pub async fn fetch_catalog() -> Result<Vec<Manifest>, String> {
    let client = download::client();
    let url = match mirror() {
        Some(m) => format!("{m}/catalog.json"),
        None => CATALOG_URL.to_string(),
    };
    let bytes = get_bytes(&client, &url).await?;
    let sig = String::from_utf8(get_bytes(&client, &format!("{url}.sig")).await?).map_err(|_| "firma non valida")?;
    catalog::verify_signature(&bytes, &sig, catalog::PUBLIC_KEY_HEX)?;
    let cat = catalog::Catalog::parse(&bytes, mirror().is_some())?;
    let mut out = Vec::new();
    for e in &cat.modules {
        let mb = get_bytes(&client, &e.manifest_url).await?;
        catalog::check_manifest(&mb, &e.manifest_sha256)?;
        let mut m = Manifest::parse(std::str::from_utf8(&mb).map_err(|_| "manifest non valido")?)?;
        m.source_sha256 = e.manifest_sha256.to_lowercase();
        if m.id != e.id || m.version != e.version {
            return Err(format!("manifest incoerente con il catalogo: {}", e.id));
        }
        if let Some(mr) = mirror() {
            m.base_url = mr.clone();
            m.base_model.base_url = format!("{mr}/base");
        }
        m.validate(mirror().is_some())?;
        out.push(m);
    }
    Ok(out)
}

pub async fn fetch_manifest(id: &str) -> Result<Manifest, String> {
    fetch_catalog().await?.into_iter().find(|m| m.id == id).ok_or_else(|| format!("modulo {id} non presente nel catalogo"))
}

pub fn installed_sha(layout: &install::Layout) -> Option<String> {
    let t = std::fs::read_to_string(layout.marker()).ok()?;
    serde_json::from_str::<serde_json::Value>(&t).ok()?["manifest_sha256"].as_str().map(String::from)
}

pub fn installed_version(layout: &install::Layout) -> Option<String> {
    let t = std::fs::read_to_string(layout.marker()).ok()?;
    serde_json::from_str::<serde_json::Value>(&t).ok()?["version"].as_str().map(String::from)
}

#[tauri::command]
async fn get_catalog(app: AppHandle, hub: State<'_, Hub>) -> Result<Vec<ModuleInfo>, String> {
    let data = load_settings(&app).data_dir;
    Ok(fetch_catalog()
        .await?
        .into_iter()
        .map(|m| {
            let layout = install::Layout::new(&data, &m.id);
            let iv = installed_version(&layout);
            let isha = installed_sha(&layout);
            let update_available = iv.as_deref().map(|v| catalog::needs_update(v, isha.as_deref(), &m.version, &m.source_sha256)).unwrap_or(false);
            ModuleInfo { running: is_running(&app, &hub, &m.id), installed_version: iv, update_available, total_bytes: m.total_bytes(), manifest: m }
        })
        .collect())
}

/// Icona e banner di un modulo come data URL (scaricati una volta, verificati sha256, tenuti in cache).
#[tauri::command]
async fn module_media(app: AppHandle, id: String) -> Result<HashMap<String, String>, String> {
    use base64::Engine;
    let m = fetch_manifest(&id).await?;
    let Some(media) = m.media.clone() else { return Ok(HashMap::new()) };
    let dir = load_settings(&app).data_dir.join("media").join(&m.id);
    let client = download::client();
    let mut out = HashMap::new();
    for (k, f) in [("icon", media.icon), ("banner", media.banner)] {
        let dest = dir.join(&f.path);
        download::fetch_retry(&client, &format!("{}/{}", m.base_url, f.path), &dest, &f, &AtomicBool::new(false), &|_| {})
            .await
            .map_err(|e| e.to_string())?;
        let mime = if f.path.ends_with(".svg") { "image/svg+xml" } else { "image/png" };
        let b = std::fs::read(&dest).map_err(|e| e.to_string())?;
        out.insert(k.to_string(), format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(b)));
    }
    Ok(out)
}

/// Elenco (url, destinazione, voce) di tutti i file da scaricare.
fn plan(m: &Manifest, layout: &install::Layout) -> Vec<(String, PathBuf, FileEntry, &'static str)> {
    let mut v = vec![(format!("{}/{}", m.base_url, m.code.path), layout.downloads().join(&m.code.path), m.code.clone(), "code")];
    for f in &m.weights.files {
        v.push((format!("{}/{}/{}", m.base_url, m.weights.dir, f.path), layout.weights().join(&f.path), f.clone(), "weights"));
    }
    for f in &m.base_model.files {
        v.push((format!("{}/{}", m.base_model.base_url, f.path), layout.base().join(&f.path), f.clone(), "base"));
    }
    v
}

#[tauri::command]
async fn install_module(app: AppHandle, hub: State<'_, Hub>, id: String, on_event: Channel<InstallEvent>) -> Result<(), String> {
    if is_running(&app, &hub, &id) {
        return Err("chiudi il modulo prima di aggiornarlo".into());
    }
    if hub.installing.swap(true, Ordering::SeqCst) {
        return Err("un'installazione è già in corso".into());
    }
    hub.cancel.store(false, Ordering::SeqCst);
    let r = match fetch_manifest(&id).await {
        Ok(m) => {
            let ch = on_event.clone();
            let ev: Emit = Arc::new(move |e| {
                ch.send(e).ok();
            });
            run_install(&m, &load_settings(&app).data_dir, &uv_path(&app), hub.cancel.clone(), ev).await
        }
        Err(e) => Err(e),
    };
    hub.installing.store(false, Ordering::SeqCst);
    match &r {
        Ok(()) => on_event.send(InstallEvent::Done).ok(),
        Err(e) => on_event.send(InstallEvent::Error { message: e.clone() }).ok(),
    };
    r
}

pub type Emit = Arc<dyn Fn(InstallEvent) + Send + Sync>;

/// Installazione completa di un modulo (indipendente dall'interfaccia: usata anche dall'esempio `cli` per i test end-to-end).
pub async fn run_install(m: &Manifest, data_dir: &std::path::Path, uv: &std::path::Path, cancel: Arc<AtomicBool>, ev: Emit) -> Result<(), String> {
    let layout = install::Layout::new(data_dir, &m.id);
    let need = m.total_bytes() as f32 / 1e9 + 6.0; // + ambiente Python (~6 GB con CUDA)
    std::fs::create_dir_all(&layout.root).map_err(|e| e.to_string())?;
    let free = hardware::disk_free_gb(&layout.root);
    if free > 0.0 && free < need {
        return Err(format!("spazio insufficiente: servono circa {need:.0} GB, liberi {free:.0} GB"));
    }
    ev(InstallEvent::Log { line: format!("Cartella di installazione: {}", layout.root.display()) });
    ev(InstallEvent::Log { line: format!("Spazio libero: {free:.0} GB · richiesto circa {need:.0} GB") });
    ev(InstallEvent::Log { line: format!("{} {} · {} file da scaricare e verificare", m.id, m.version, plan(m, &layout).len()) });
    let client = download::client();
    let total = m.total_bytes();
    let done = Arc::new(AtomicU64::new(0));
    let t0 = std::time::Instant::now();
    let items = plan(m, &layout);
    let fetch_one = |url: String, dest: PathBuf, entry: FileEntry| {
        let (client, cancel, done, ev) = (client.clone(), cancel.clone(), done.clone(), ev.clone());
        async move {
            let before = done.load(Ordering::Relaxed);
            let (d2, ev2, name) = (done.clone(), ev.clone(), entry.path.clone());
            let last = Arc::new(Mutex::new(std::time::Instant::now()));
            let on = move |b: u64| {
                let now = d2.fetch_add(b, Ordering::Relaxed) + b;
                let mut l = last.lock().unwrap();
                if l.elapsed().as_millis() >= 200 {
                    *l = std::time::Instant::now();
                    let bps = now as f64 / t0.elapsed().as_secs_f64().max(0.001);
                    ev2(InstallEvent::Progress { done: now, total, bps, file: name.clone() });
                }
            };
            if let Err(e) = download::fetch_retry(&client, &url, &dest, &entry, &cancel, &on).await {
                ev(InstallEvent::Log { line: format!("ERRORE {}: {e}", entry.path) });
                return Err(e.to_string());
            }
            ev(InstallEvent::Log { line: format!("OK  {}  ({:.1} MB, sha256 {}…)", entry.path, entry.size as f64 / 1e6, &entry.sha256[..12]) });
            done.store(before + entry.size, Ordering::Relaxed); // corregge eventuali byte ripetuti da un nuovo tentativo
            Ok::<(), String>(())
        }
    };
    // 1) codice, estratto subito: serve all'ambiente Python
    ev(InstallEvent::Phase { name: "code".into() });
    let (url, dest, entry, _) = items[0].clone();
    fetch_one(url, dest, entry).await?;
    let zip = layout.downloads().join(&m.code.path);
    let code = layout.code();
    let n = tauri::async_runtime::spawn_blocking(move || install::extract_zip(&zip, &code)).await.map_err(|e| e.to_string())??;
    ev(InstallEvent::Log { line: format!("Codice estratto: {n} file") });
    // 2) ambiente Python in parallelo ai download dei pesi (uv scarica Python e le librerie mentre scarichiamo il modello)
    ev(InstallEvent::Log { line: "Ambiente Python: avviato in parallelo ai download (uv, versioni bloccate)".into() });
    let mut cmd = install::uv_sync_command(uv, &layout, data_dir, &m.entry.cwd, &m.requirements.python);
    cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("uv non avviabile ({}): {e}", uv.display()))?;
    let err = child.stderr.take().unwrap();
    let ev3 = ev.clone();
    let reader = tokio::spawn(async move {
        use tokio::io::AsyncBufReadExt;
        let mut lines = tokio::io::BufReader::new(err).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            ev3(InstallEvent::Log { line: format!("python: {}", l.trim()) });
        }
    });
    // avanzamento stimato dell'ambiente: crescita di cache uv + Python gestito rispetto alla stima del manifest
    let env_total = if m.requirements.env_bytes > 0 { m.requirements.env_bytes } else { 5_000_000_000 };
    let env_dirs = [data_dir.join("cache").join("uv"), data_dir.join("python")];
    let env_start: u64 = env_dirs.iter().map(|d| install::dir_bytes(d)).sum();
    let env_done = Arc::new(AtomicBool::new(false));
    let (ev4, flag) = (ev.clone(), env_done.clone());
    let watcher = tokio::spawn(async move {
        while !flag.load(Ordering::Relaxed) {
            let dirs = env_dirs.clone();
            let now: u64 = tauri::async_runtime::spawn_blocking(move || dirs.iter().map(|d| install::dir_bytes(d)).sum()).await.unwrap_or(0);
            let grown = now.saturating_sub(env_start).min(env_total * 99 / 100);
            ev4(InstallEvent::EnvProgress { done: grown, total: env_total });
            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        }
    });
    // 3) pesi e modello base
    let mut phase = "code";
    for (url, dest, entry, ph) in items.into_iter().skip(1) {
        if ph != phase {
            phase = ph;
            ev(InstallEvent::Phase { name: ph.into() });
        }
        if let Err(e) = fetch_one(url, dest, entry).await {
            env_done.store(true, Ordering::Relaxed);
            child.kill().await.ok();
            return Err(e);
        }
    }
    ev(InstallEvent::Progress { done: total, total, bps: 0.0, file: String::new() });
    // 4) attesa della fine dell'ambiente Python
    ev(InstallEvent::Phase { name: "env".into() });
    loop {
        if cancel.load(Ordering::Relaxed) {
            env_done.store(true, Ordering::Relaxed);
            child.kill().await.ok();
            return Err("installazione annullata".into());
        }
        if let Some(st) = child.try_wait().map_err(|e| e.to_string())? {
            reader.await.ok();
            if !st.success() {
                env_done.store(true, Ordering::Relaxed);
                return Err("creazione dell'ambiente Python non riuscita (vedi Dettagli tecnici)".into());
            }
            env_done.store(true, Ordering::Relaxed);
            watcher.await.ok();
            ev(InstallEvent::EnvProgress { done: env_total, total: env_total });
            ev(InstallEvent::Log { line: "Ambiente Python pronto".into() });
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }
    let marker = serde_json::json!({"version": m.version, "id": m.id, "manifest_sha256": m.source_sha256, "entry": m.entry.python, "cwd": m.entry.cwd, "installed_at": std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)});
    std::fs::write(layout.marker(), marker.to_string()).map_err(|e| e.to_string())?;
    ev(InstallEvent::Log { line: "Installazione completata".into() });
    std::fs::remove_dir_all(layout.downloads()).ok();
    Ok(())
}

fn uv_path(app: &AppHandle) -> PathBuf {
    let exe = if cfg!(windows) { "uv.exe" } else { "uv" };
    app.path()
        .resource_dir()
        .ok()
        .map(|d| d.join("bin").join(exe))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from(exe))
}

#[tauri::command]
fn cancel_install(hub: State<'_, Hub>) {
    hub.cancel.store(true, Ordering::SeqCst);
}

/// Il modulo è in esecuzione? Processo figlio di questa sessione oppure PID registrato all'avvio
/// (il launcher si chiude quando apre un modulo, quindi alla riapertura legge il file).
fn is_running(app: &AppHandle, hub: &Hub, id: &str) -> bool {
    {
        let mut c = hub.children.lock().unwrap();
        match c.get_mut(id).map(|ch| ch.try_wait()) {
            Some(Ok(None)) => return true,
            Some(_) => {
                c.remove(id);
            }
            None => {}
        }
    }
    let layout = install::Layout::new(&load_settings(app).data_dir, id);
    install::pid_alive(&layout)
}

#[tauri::command]
async fn launch_module(app: AppHandle, hub: State<'_, Hub>, id: String) -> Result<(), String> {
    // nessuna rete: si usa quanto registrato all'installazione
    let layout = install::Layout::new(&load_settings(&app).data_dir, &id);
    let marker: serde_json::Value = std::fs::read_to_string(layout.marker())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or("modulo non installato")?;
    if is_running(&app, &hub, &id) {
        return Ok(());
    }
    let entry = marker["entry"].as_str().unwrap_or("eegassist.main").to_string();
    let cwd = marker["cwd"].as_str().unwrap_or("app").to_string();
    let child = spawn_module(&layout, &entry, &cwd)?;
    std::fs::write(layout.root.join("running.pid"), child.id().to_string()).ok();
    hub.children.lock().unwrap().insert(id, child);
    // il modulo prosegue da solo: il launcher si chiude per lasciare spazio (e memoria) all'app
    let h = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1200));
        h.exit(0);
    });
    Ok(())
}

pub fn spawn_module(layout: &install::Layout, entry: &str, cwd: &str) -> Result<std::process::Child, String> {
    if !manifest::safe_rel(cwd) || !entry.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_') {
        return Err("voce di avvio non valida".into());
    }
    let mut c = std::process::Command::new(layout.python());
    c.args(["-m", entry])
        .current_dir(layout.code().join(cwd))
        .env("ALMA_EEG_WEIGHTS", layout.weights())
        .env("ALMA_BASE_MODEL", layout.base())
        .env("HF_HOME", layout.root.join("hf"))
        .env("HF_HUB_OFFLINE", "1")
        .env("PYTHONUTF8", "1");
    c.spawn().map_err(|e| format!("avvio non riuscito: {e}"))
}

#[tauri::command]
fn uninstall_module(app: AppHandle, hub: State<'_, Hub>, id: String) -> Result<(), String> {
    if hub.installing.load(Ordering::SeqCst) {
        return Err("attendi la fine dell'installazione in corso".into());
    }
    if is_running(&app, &hub, &id) {
        return Err("chiudi il modulo prima di disinstallarlo".into());
    }
    let data = load_settings(&app).data_dir;
    install::uninstall(&install::Layout::new(&data, &id), &data)
}

#[tauri::command]
fn module_running(app: AppHandle, hub: State<'_, Hub>, id: String) -> bool {
    is_running(&app, &hub, &id)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Hub::default())
        .invoke_handler(tauri::generate_handler![
            get_settings,
            set_settings,
            get_hardware,
            disk_free,
            get_catalog,
            module_media,
            install_module,
            cancel_install,
            launch_module,
            uninstall_module,
            module_running
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

