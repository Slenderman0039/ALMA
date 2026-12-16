export type Lang = "it" | "en";

const T = {
  it: {
    skip: "Vai al contenuto", navMain: "Navigazione principale", navHome: "Moduli", navPerf: "Prestazioni", navSettings: "Impostazioni",
    navAbout: "Crediti", local: "Tutto in locale · nessuna telemetria",
    wzTitle1: "Benvenuto in ALMA", wzLead1: "ALMA installa e avvia sul tuo computer i modelli di intelligenza artificiale della gamma ALMA. Tutto resta in locale: nessun dato lascia il PC.",
    language: "Lingua", theme: "Tema", themeSystem: "Sistema", themeLight: "Chiaro", themeDark: "Scuro",
    next: "Avanti", back: "Indietro", step: "Passo {n} di 3",
    wzTitle2: "Il tuo computer", wzLead2: "Controllo dell'hardware per scegliere il motore più adatto.",
    checking: "Controllo in corso…", gpuOk: "Scheda NVIDIA adatta: motore CUDA (veloce)", gpuNone: "Nessuna scheda NVIDIA adatta: motore su CPU (più lento)",
    ram: "Memoria RAM", disk: "Spazio libero", cpu: "Processore", gpu: "Scheda video", engine: "Motore consigliato",
    wzTitle3: "Primo modulo", wzLead3: "Scegli cosa installare. Il download riprende da dove si era fermato se si interrompe.",
    install: "Installa", open: "Apri", opening: "Avvio…", running: "In esecuzione", notInstalled: "Non installato", installed: "Installato",
    cancel: "Annulla", retry: "Riprova", size: "Download", diskNeed: "Spazio richiesto", version: "Versione", license: "Licenza pesi",
    accept: "Ho capito che ALMA-EEG è uno strumento di ricerca, non un dispositivo medico, e che ogni risultato va rivisto da un neurofisiologo.",
    acceptNeeded: "Per continuare conferma di aver letto l'avviso.",
    disclaimerTitle: "Non è un dispositivo medico",
    disclaimer: "ALMA-EEG è uno strumento di ricerca: non è approvato come dispositivo medico e non serve a fare diagnosi. Ogni risultato va rivisto da un neurofisiologo.",
    phases: { code: "Codice", weights: "Pesi del modello", base: "Modello base", extract: "Estrazione", env: "Ambiente Python" },
    envMsg: "Python e librerie (PyTorch con CUDA) si scaricano in parallelo al modello: stima basata sui GB preparati.",
    uninstall: "Disinstalla", uninstallConfirm: "Disinstallare {name}? Verranno eliminati modello e ambiente di questo modulo.", uninstalled: "{name} disinstallato",
    updateTo: "Aggiorna a v{v}", update: "Aggiorna", updateAvailable: "Aggiornamento disponibile", updateToast: "{name}: disponibile la versione {v}", newToast: "Nuovo modulo disponibile: {name}",
    installTo: "Cartella di installazione", change: "Cambia…", chooseFolder: "Scegli dove installare ALMA", freeOn: "{gb} GB liberi",
    notEnough: "Spazio insufficiente: servono almeno {need} GB, liberi {free} GB. Scegli un altro disco.", folderHelp: "Modello, pesi e ambiente Python verranno salvati qui. Puoi scegliere anche un altro disco.",
    envFinishing: "Ultimi passaggi dell'ambiente Python…", modelFiles: "Modello e pesi", verified: "Tutti i file scaricati e verificati (sha256)",
    eta: "circa {t} rimanenti", speed: "{v}/s", verifying: "verifica sha256 di ogni file", details: "Dettagli tecnici",
    doneTitle: "Installazione completata", doneLead: "Il modulo è pronto. Al primo avvio il modello impiega circa un minuto a caricarsi.",
    homeTitle: "Moduli", homeLead: "I modelli ALMA disponibili e installati. Nuovi modelli e aggiornamenti compaiono qui in automatico.",
    catalogError: "Catalogo non raggiungibile. Controlla la connessione e riprova.",
    perfTitle: "Prestazioni", perfLead: "Hardware rilevato e motore usato dai modelli.", refresh: "Aggiorna",
    setTitle: "Impostazioni", dataDir: "Cartella dei dati", dataDirHelp: "Dove vengono salvati modelli e ambienti (servono circa 20 GB). Percorso assoluto, es. D:\\ALMA.",
    dataDirErr: "Inserisci un percorso assoluto (es. D:\\ALMA).", save: "Salva", saved: "Impostazioni salvate",
    privacyTitle: "Privacy", privacy: "ALMA funziona interamente sul tuo computer. Si collega a Internet solo per scaricare i file elencati nel catalogo (Hugging Face, GitHub), verificandone l'impronta sha256. Nessuna telemetria, nessun account.",
    aboutTitle: "Crediti e licenze", authors: "Autore", idea: "Idea del modello", licenseCode: "Licenza", hubPurpose: "Cos'è", hubPurposeText: "Launcher dei modelli ALMA: installa, verifica e avvia i moduli in locale.", thirdParty: "Software di terze parti", modulesOwnCredits: "Ogni modulo (per esempio ALMA-EEG) riporta autore, crediti e licenze nella propria app.",
    aboutCode: "Codice dell'app e del launcher: Apache 2.0. Pesi addestrati: CC BY-NC 4.0 (uso non commerciale).",
    aboutBase: "Modello base: Qwen3-VL-4B-Instruct (Qwen Team, Alibaba Cloud), Apache 2.0, scaricato dalla sua fonte originale.",
    aboutData: "Addestrato su dati pubblici (vEpiSet, NMT, NMT-Events, CHB-MIT, Siena, HMS), citati nella scheda del modello. Nessun dato di pazienti è distribuito.",
    aboutAssets: "Font Figtree (SIL OFL 1.1), icone Lucide (ISC).",
    errGeneric: "Si è verificato un errore",
  },
  en: {
    skip: "Skip to content", navMain: "Main navigation", navHome: "Modules", navPerf: "Performance", navSettings: "Settings",
    navAbout: "Credits", local: "Fully local · no telemetry",
    wzTitle1: "Welcome to ALMA", wzLead1: "ALMA installs and runs the ALMA family of AI models on your computer. Everything stays local: no data leaves your PC.",
    language: "Language", theme: "Theme", themeSystem: "System", themeLight: "Light", themeDark: "Dark",
    next: "Next", back: "Back", step: "Step {n} of 3",
    wzTitle2: "Your computer", wzLead2: "Checking your hardware to pick the best engine.",
    checking: "Checking…", gpuOk: "Suitable NVIDIA GPU: CUDA engine (fast)", gpuNone: "No suitable NVIDIA GPU: CPU engine (slower)",
    ram: "RAM", disk: "Free space", cpu: "Processor", gpu: "Graphics card", engine: "Recommended engine",
    wzTitle3: "First module", wzLead3: "Choose what to install. Downloads resume where they stopped if interrupted.",
    install: "Install", open: "Open", opening: "Starting…", running: "Running", notInstalled: "Not installed", installed: "Installed",
    cancel: "Cancel", retry: "Retry", size: "Download", diskNeed: "Disk needed", version: "Version", license: "Weights license",
    accept: "I understand that ALMA-EEG is a research tool, not a medical device, and that every result must be reviewed by a neurophysiologist.",
    acceptNeeded: "Please confirm you have read the notice to continue.",
    disclaimerTitle: "Not a medical device",
    disclaimer: "ALMA-EEG is a research tool: it is not approved as a medical device and must not be used for diagnosis. Every result must be reviewed by a neurophysiologist.",
    phases: { code: "Code", weights: "Model weights", base: "Base model", extract: "Extracting", env: "Python environment" },
    envMsg: "Python and libraries (PyTorch with CUDA) download in parallel with the model: estimate based on prepared GB.",
    uninstall: "Uninstall", uninstallConfirm: "Uninstall {name}? Its model and environment will be deleted.", uninstalled: "{name} uninstalled",
    updateTo: "Update to v{v}", update: "Update", updateAvailable: "Update available", updateToast: "{name}: version {v} available", newToast: "New module available: {name}",
    installTo: "Install folder", change: "Change…", chooseFolder: "Choose where to install ALMA", freeOn: "{gb} GB free",
    notEnough: "Not enough space: at least {need} GB needed, {free} GB free. Choose another drive.", folderHelp: "Model, weights and Python environment will be stored here. You can pick another drive.",
    envFinishing: "Finishing the Python environment…", modelFiles: "Model and weights", verified: "All files downloaded and verified (sha256)",
    eta: "about {t} left", speed: "{v}/s", verifying: "sha256 check of every file", details: "Technical details",
    doneTitle: "Installation complete", doneLead: "The module is ready. On first start the model takes about a minute to load.",
    homeTitle: "Modules", homeLead: "Available and installed ALMA models. New models and updates appear here automatically.",
    catalogError: "Catalog unreachable. Check your connection and retry.",
    perfTitle: "Performance", perfLead: "Detected hardware and the engine used by the models.", refresh: "Refresh",
    setTitle: "Settings", dataDir: "Data folder", dataDirHelp: "Where models and environments are stored (about 20 GB). Absolute path, e.g. D:\\ALMA.",
    dataDirErr: "Enter an absolute path (e.g. D:\\ALMA).", save: "Save", saved: "Settings saved",
    privacyTitle: "Privacy", privacy: "ALMA runs entirely on your computer. It connects to the Internet only to download the files listed in the catalog (Hugging Face, GitHub), checking their sha256 fingerprint. No telemetry, no account.",
    aboutTitle: "Credits and licenses", authors: "Author", idea: "Model idea", licenseCode: "License", hubPurpose: "What it is", hubPurposeText: "Launcher for ALMA models: installs, verifies and runs modules locally.", thirdParty: "Third-party software", modulesOwnCredits: "Each module (e.g. ALMA-EEG) shows its author, credits and licenses inside its own app.",
    aboutCode: "App and launcher code: Apache 2.0. Trained weights: CC BY-NC 4.0 (non-commercial).",
    aboutBase: "Base model: Qwen3-VL-4B-Instruct (Qwen Team, Alibaba Cloud), Apache 2.0, downloaded from its original source.",
    aboutData: "Trained on public data (vEpiSet, NMT, NMT-Events, CHB-MIT, Siena, HMS), cited in the model card. No patient data is distributed.",
    aboutAssets: "Figtree font (SIL OFL 1.1), Lucide icons (ISC).",
    errGeneric: "An error occurred",
  },
};

export type Dict = typeof T.it;
let lang: Lang = "it";
export const setLang = (l: Lang) => { lang = l; document.documentElement.lang = l; };
export const getLang = () => lang;
export const t = (): Dict => T[lang];
export const fmt = (s: string, v: Record<string, string | number>) => s.replace(/\{(\w+)\}/g, (_, k) => String(v[k] ?? ""));

export function applyStatic() {
  const d = t() as unknown as Record<string, string>;
  document.querySelectorAll<HTMLElement>("[data-i18n]").forEach((el) => { const k = el.dataset.i18n!; if (typeof d[k] === "string") el.textContent = d[k]; });
  document.querySelectorAll<HTMLElement>("[data-i18n-aria]").forEach((el) => { const k = el.dataset.i18nAria!; if (typeof d[k] === "string") el.setAttribute("aria-label", d[k]); });
}
