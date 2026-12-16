//! Prova end-to-end senza interfaccia: `cargo run --example cli -- install <data_dir> <uv>` (catalogo da ALMA_HUB_MIRROR o ufficiale).
use hub_lib::{fetch_manifest, install::Layout, installed_version, run_install, spawn_module, Emit, InstallEvent};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = PathBuf::from(a.get(2).expect("data_dir"));
    let m = fetch_manifest("alma-eeg").await.expect("manifest");
    match a.get(1).map(String::as_str) {
        Some("install") => {
            let uv = PathBuf::from(a.get(3).map(String::as_str).unwrap_or("uv"));
            let last = Arc::new(std::sync::Mutex::new(String::new()));
            let ev: Emit = Arc::new(move |e| match e {
                InstallEvent::Phase { name } => println!("FASE {name}"),
                InstallEvent::Progress { done, total, bps, file } => {
                    let mut l = last.lock().unwrap();
                    if *l != file {
                        println!("  {file} ({:.0}% · {:.0} MB/s)", done as f64 * 100.0 / total.max(1) as f64, bps / 1e6);
                        *l = file;
                    }
                }
                InstallEvent::EnvProgress { .. } => {}
                InstallEvent::Log { line } => println!("  {line}"),
                InstallEvent::Done => println!("FATTO"),
                InstallEvent::Error { message } => println!("ERRORE {message}"),
            });
            let t0 = std::time::Instant::now();
            let r = run_install(&m, &data, &uv, Arc::new(AtomicBool::new(false)), ev).await;
            println!("esito: {r:?} in {:.0} s", t0.elapsed().as_secs_f64());
        }
        Some("launch") => {
            let l = Layout::new(&data, &m.id);
            println!("installato: {:?}", installed_version(&l));
            let mut c = spawn_module(&l, &m.entry.python, &m.entry.cwd).expect("spawn");
            println!("avviato pid {}", c.id());
            if a.get(3).map(String::as_str) == Some("--wait") {
                c.wait().ok();
            }
        }
        _ => eprintln!("uso: cli install|launch <data_dir> [uv]"),
    }
}
