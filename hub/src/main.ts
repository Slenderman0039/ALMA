import { Channel, invoke } from "@tauri-apps/api/core";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { applyStatic, fmt, getLang, setLang, t, type Lang } from "./i18n";

// ---------------------------------------------------------------- tipi (speculari a src-tauri/src/lib.rs)
type Settings = { data_dir: string; lang: Lang; theme: "system" | "light" | "dark"; first_run_done: boolean };
type Gpu = { name: string; vram_gb: number; driver: string };
type Hardware = { os: string; cpu: string; cores: number; ram_gb: number; gpus: Gpu[]; disk_free_gb: number; engine: string };
type Localized = { it: string; en: string };
type Manifest = { id: string; version: string; name: Localized; summary: Localized; authors: string[]; credits: string[];
  license: { code: string; weights: string }; medical_disclaimer: boolean; requirements: { min_ram_gb: number; disk_gb: number } };
type ModuleInfo = { manifest: Manifest; installedVersion: string | null; updateAvailable: boolean; running: boolean; totalBytes: number };
type InstallEvent =
  | { event: "phase"; data: { name: string } }
  | { event: "progress"; data: { done: number; total: number; bps: number; file: string } }
  | { event: "envProgress"; data: { done: number; total: number } }
  | { event: "log"; data: { line: string } }
  | { event: "done" }
  | { event: "error"; data: { message: string } };

// ---------------------------------------------------------------- DOM sicuro (solo textContent)
type Child = Node | string | null | undefined | false;
function h<K extends keyof HTMLElementTagNameMap>(tag: K, attrs: Record<string, string | boolean | ((e: Event) => void)> = {}, ...kids: Child[]) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (typeof v === "function") el.addEventListener(k.slice(2), v as EventListener);
    else if (v === true) el.setAttribute(k, "");
    else if (v !== false) el.setAttribute(k, v);
  }
  for (const c of kids) if (c !== null && c !== undefined && c !== false) el.append(c);
  return el;
}
const icon = (name: string, cls = "") => h("i", { class: `ico i-${name} ${cls}`.trim(), "aria-hidden": "true" });
const loc = (l: Localized) => l[getLang()];
const licName = (spdx: string) => ({ "CC-BY-NC-4.0": "CC BY-NC 4.0", "Apache-2.0": "Apache 2.0" } as Record<string, string>)[spdx] ?? spdx;
const main = () => document.getElementById("main")!;
const gb = (b: number) => (b / 1e9).toLocaleString(getLang(), { maximumFractionDigits: 1 }) + " GB";
const mb = (b: number) => (b / 1e6).toLocaleString(getLang(), { maximumFractionDigits: 1 }) + " MB";
function dur(s: number) {
  if (!isFinite(s) || s <= 0) return "—";
  const m = Math.round(s / 60);
  return m < 1 ? "<1 min" : m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`;
}
let toastTimer = 0;
function toast(msg: string) {
  const el = document.getElementById("toast")!;
  el.textContent = msg; el.dataset.show = "1";
  clearTimeout(toastTimer); toastTimer = window.setTimeout(() => (el.dataset.show = "0"), 3500);
}
function errorBox(msg: string) {
  return h("div", { class: "notice error", role: "alert" }, icon("circle-x"), h("p", {}, msg));
}

// ---------------------------------------------------------------- stato
let settings: Settings;
let hw: Hardware | null = null;
const install = { id: "", active: false, phase: "", done: 0, total: 0, bps: 0, file: "", log: [] as string[], error: "", envDone: 0, envTotal: 0, envStarted: false };
const PHASES = ["code", "weights", "base", "env"] as const;

function applyTheme() {
  const dark = settings.theme === "dark" || (settings.theme === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.dataset.theme = dark ? "dark" : "light";
}
async function saveSettings(s: Partial<Settings>) {
  settings = { ...settings, ...s };
  await invoke("set_settings", { settings });
  setLang(settings.lang); applyTheme(); applyStatic();
}

// ---------------------------------------------------------------- navigazione
type View = "home" | "perf" | "settings" | "about";
let current: View = "home";
function go(v: View) {
  current = v;
  document.querySelectorAll<HTMLButtonElement>(".nav-btn").forEach((b) => {
    if (b.dataset.view === v) b.setAttribute("aria-current", "page"); else b.removeAttribute("aria-current");
  });
  ({ home: viewHome, perf: viewPerf, settings: viewSettings, about: viewAbout })[v]();
  main().focus({ preventScroll: true });
}

// ---------------------------------------------------------------- primo avvio
async function wizard(step = 1) {
  document.body.classList.add("wiz");
  const L = t();
  const dots = h("div", { class: "dots", "aria-label": fmt(L.step, { n: step }), role: "img" }, ...[1, 2, 3].map((i) => h("span", { "data-on": i <= step ? "1" : "0" })));
  const wrap = h("section", { class: "wizard" }, h("div", { class: "row" }, h("img", { src: "/alma-mark.svg", alt: "", width: "40", height: "40" }), dots));
  main().replaceChildren(wrap);
  if (step === 1) {
    const langSeg = h("div", { class: "seg", role: "group", "aria-label": L.language },
      ...(["it", "en"] as Lang[]).map((l) => h("button", { "aria-pressed": String(settings.lang === l), onclick: async () => { await saveSettings({ lang: l }); wizard(1); } }, l === "it" ? "Italiano" : "English")));
    const themeSeg = h("div", { class: "seg", role: "group", "aria-label": L.theme },
      ...(["system", "light", "dark"] as const).map((th) => h("button", { "aria-pressed": String(settings.theme === th), onclick: async () => { await saveSettings({ theme: th }); wizard(1); } },
        th === "system" ? L.themeSystem : th === "light" ? L.themeLight : L.themeDark)));
    wrap.append(h("h1", {}, L.wzTitle1), h("p", { class: "lead" }, L.wzLead1),
      h("div", { class: "card stack" }, h("div", { class: "field" }, h("span", { class: "muted" }, L.language), langSeg), h("div", { class: "field" }, h("span", { class: "muted" }, L.theme), themeSeg)),
      h("div", { class: "row" }, h("button", { class: "btn primary", onclick: () => wizard(2) }, L.next, icon("chevron-right"))));
  } else if (step === 2) {
    const box = h("div", { class: "card", "aria-live": "polite" }, h("p", { class: "muted" }, L.checking));
    wrap.append(h("h1", {}, L.wzTitle2), h("p", { class: "lead" }, L.wzLead2), box,
      h("div", { class: "row" }, h("button", { class: "btn", onclick: () => wizard(1) }, icon("chevron-left"), L.back), h("button", { class: "btn primary", onclick: () => wizard(3) }, L.next, icon("chevron-right"))));
    hw = hw ?? (await invoke<Hardware>("get_hardware"));
    box.replaceChildren(hwList(hw));
  } else {
    wrap.append(h("h1", {}, L.wzTitle3), h("p", { class: "lead" }, L.wzLead3));
    const slot = h("div", { class: "skeleton" });
    wrap.append(slot);
    if (!install.active) wrap.append(h("div", { class: "row" }, h("button", { class: "btn", onclick: () => wizard(2) }, icon("chevron-left"), L.back)));
    try {
      const mods = await invoke<ModuleInfo[]>("get_catalog");
      slot.replaceWith(...mods.map((m) => moduleCard(m, true)));
    } catch (e) {
      slot.replaceWith(errorBox(`${L.catalogError} (${e})`), h("button", { class: "btn", onclick: () => wizard(3) }, icon("refresh-ccw"), L.retry));
    }
  }
}
function finishWizard() {
  document.body.classList.remove("wiz");
  saveSettings({ first_run_done: true }).then(() => go("home"));
}

function hwList(x: Hardware) {
  const L = t();
  const g = x.gpus[0];
  const ok = x.engine === "cuda";
  return h("div", { class: "stack" },
    h("div", { class: ok ? "notice ok" : "notice" }, icon(ok ? "circle-check" : "triangle-alert"), h("p", {}, ok ? L.gpuOk : L.gpuNone)),
    h("div", { class: "hw-list" },
      h("div", { class: "hw-item" }, icon("zap"), h("span", {}, `${L.gpu}: `, h("b", {}, g ? `${g.name} · ${g.vram_gb} GB` : "—"))),
      h("div", { class: "hw-item" }, icon("cpu"), h("span", {}, `${L.cpu}: `, h("b", {}, `${x.cpu} · ${x.cores} core`))),
      h("div", { class: "hw-item" }, icon("activity"), h("span", {}, `${L.ram}: `, h("b", {}, `${x.ram_gb} GB`))),
      h("div", { class: "hw-item" }, icon("download"), h("span", {}, `${L.disk}: `, h("b", {}, `${x.disk_free_gb.toFixed(0)} GB`))),
      h("div", { class: "hw-item" }, icon("gauge"), h("span", {}, `${L.engine}: `, h("b", {}, ok ? "CUDA" : "CPU")))));
}

// ---------------------------------------------------------------- scheda modulo
function moduleCard(m: ModuleInfo, inWizard = false): HTMLElement {
  const L = t();
  const man = m.manifest;
  const card = h("article", { class: "card module", "aria-labelledby": `mod-${man.id}` });
  const iconEl = h("img", { class: "module-icon", src: "/alma-mark.svg", alt: "", width: "48", height: "48" });
  const bannerEl = h("img", { class: "module-banner placeholder", alt: loc(man.name), width: "1280", height: "280",
    src: "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='1280' height='280'/>" });
  const mine = install.active && install.id === man.id;
  const status = mine ? h("span", { class: "badge info" }, icon("loader-circle", "sm spin"), L.phases[install.phase as keyof typeof L.phases] ?? "…")
    : m.running ? h("span", { class: "badge ok" }, icon("activity", "sm"), L.running)
    : m.updateAvailable ? h("span", { class: "badge info" }, icon("download", "sm"), L.updateAvailable)
    : m.installedVersion ? h("span", { class: "badge ok" }, icon("circle-check", "sm"), `${L.installed} · v${m.installedVersion}`)
    : h("span", { class: "badge warn" }, L.notInstalled);
  const body = h("div", { class: "stack" },
    h("div", { class: "module-head" },
      iconEl,
      h("div", { class: "module-title" }, h("h2", { id: `mod-${man.id}` }, loc(man.name)), h("p", { class: "muted" }, `${man.authors.join(", ")} · v${man.version}`)),
      status),
    h("p", { class: "lead" }, loc(man.summary)),
    h("div", { class: "facts" },
      h("div", { class: "fact" }, h("b", {}, gb(m.totalBytes)), h("span", {}, L.size)),
      h("div", { class: "fact" }, h("b", {}, `${man.requirements.disk_gb} GB`), h("span", {}, L.diskNeed)),
      h("div", { class: "fact" }, h("b", {}, `${man.requirements.min_ram_gb} GB`), h("span", {}, L.ram)),
      h("div", { class: "fact" }, h("b", {}, licName(man.license.weights)), h("span", {}, L.license))));
  card.append(bannerEl, body);
  loadMedia(man.id).then((md) => {
    if (md.icon) (iconEl as HTMLImageElement).src = md.icon;
    if (md.banner) { (bannerEl as HTMLImageElement).src = md.banner; bannerEl.classList.remove("placeholder"); }
  });

  if (mine) {
    body.append(progressBlock());
  } else if (!m.installedVersion) {
    let accepted = false;
    const err = h("p", { class: "err", role: "alert" });
    const chk = h("input", { type: "checkbox", id: `acc-${man.id}`, onchange: (e: Event) => { accepted = (e.target as HTMLInputElement).checked; err.textContent = ""; } });
    if (man.medical_disclaimer) {
      body.append(h("div", { class: "notice" }, icon("shield-check"), h("div", { class: "stack" }, h("h3", {}, L.disclaimerTitle),
        h("label", { class: "check", for: `acc-${man.id}` }, chk, h("span", {}, L.accept)), err)));
    }
    if (install.error) body.append(errorBox(install.error));
    const need = man.requirements.disk_gb + 1;
    const pathEl = h("span", { class: "path mono", title: settings.data_dir }, settings.data_dir);
    const freeEl = h("span", { class: "badge info" }, "…");
    const diskErr = h("p", { class: "err", role: "alert" });
    let free = 0;
    const refreshFree = async () => {
      free = await invoke<number>("disk_free", { path: settings.data_dir });
      freeEl.textContent = fmt(L.freeOn, { gb: free.toFixed(0) });
      freeEl.className = `badge ${free >= need ? "ok" : "bad"}`;
      diskErr.textContent = free >= need ? "" : fmt(L.notEnough, { need, free: free.toFixed(0) });
    };
    refreshFree();
    body.append(h("div", { class: "folder" },
      h("div", { class: "folder-label" }, icon("download", "sm"), h("b", {}, L.installTo)),
      h("div", { class: "folder-row" }, pathEl, freeEl,
        h("button", { class: "btn", onclick: async () => {
          const dir = await openDialog({ directory: true, multiple: false, title: L.chooseFolder, defaultPath: settings.data_dir });
          if (typeof dir === "string" && dir) { await saveSettings({ data_dir: dir }); pathEl.textContent = dir; pathEl.title = dir; refreshFree(); }
        } }, L.change)),
      h("p", { class: "help" }, L.folderHelp), diskErr));
    body.append(h("div", { class: "row" }, h("button", { class: "btn primary", onclick: () => {
      if (man.medical_disclaimer && !accepted) { err.textContent = L.acceptNeeded; (chk as HTMLInputElement).focus(); return; }
      if (free > 0 && free < need) { diskErr.textContent = fmt(L.notEnough, { need, free: free.toFixed(0) }); return; }
      startInstall(inWizard, man.id);
    } }, icon("download"), install.error ? L.retry : L.install)));
  } else {
    const btn = h("button", { class: "btn primary", onclick: async () => {
      btn.setAttribute("disabled", ""); btn.textContent = L.opening;
      try { await invoke("launch_module", { id: man.id }); toast(`${loc(man.name)} · ${L.running}`); } catch (e) { toast(`${L.errGeneric}: ${e}`); }
      setTimeout(() => go("home"), 1500);
    } }, icon("chevron-right"), L.open);
    if (m.running || install.active) btn.setAttribute("disabled", "");
    const row = h("div", { class: "row" });
    if (m.updateAvailable) {
      row.append(h("button", { class: "btn primary", disabled: install.active, onclick: () => startInstall(inWizard, man.id) },
        icon("download"), m.installedVersion === man.version ? L.update : fmt(L.updateTo, { v: man.version })));
      btn.className = "btn";
    }
    row.append(btn);
    const un = h("button", { class: "btn ghost-danger", disabled: install.active || m.running, onclick: () => {
      const confirmRow = h("div", { class: "confirm", role: "alertdialog", "aria-label": L.uninstallConfirm },
        icon("triangle-alert"), h("span", {}, fmt(L.uninstallConfirm, { name: loc(man.name) })),
        h("button", { class: "btn danger-solid", onclick: async () => {
          try { await invoke("uninstall_module", { id: man.id }); toast(fmt(L.uninstalled, { name: loc(man.name) })); viewHome(); }
          catch (e) { toast(`${L.errGeneric}: ${e}`); }
        } }, L.uninstall),
        h("button", { class: "btn", onclick: () => confirmRow.replaceWith(row) }, L.cancel));
      row.replaceWith(confirmRow);
      (confirmRow.querySelector(".danger-solid") as HTMLElement).focus();
    } }, icon("x"), L.uninstall);
    row.append(h("span", { class: "spacer" }), un);
    body.append(row);
  }
  return card;
}

function bar(pct: number, label: string, cls = "") {
  const b = h("div", { class: `progress ${cls}`.trim(), role: "progressbar", "aria-valuemin": "0", "aria-valuemax": "100", "aria-valuenow": pct.toFixed(0), "aria-label": label });
  const fill = h("div"); fill.style.width = `${pct}%`; b.append(fill);
  return b;
}

function progressBlock() {
  const L = t();
  const pct = install.total ? Math.min(100, (install.done / install.total) * 100) : 0;
  const left = install.bps > 0 ? (install.total - install.done) / install.bps : NaN;
  const idx = PHASES.indexOf(install.phase as (typeof PHASES)[number]);
  const envPct = install.envTotal ? Math.min(100, (install.envDone / install.envTotal) * 100) : 0;
  const dlDone = install.total > 0 && install.done >= install.total;
  const log = h("div", { class: "log" }, install.log.slice(-300).join("\n"));
  return h("div", { class: "stack", id: "progress" },
    h("ol", { class: "steps" }, ...PHASES.map((p, i) => h("li", { "data-state": i < idx ? "done" : i === idx ? "active" : "" },
      i < idx ? icon("circle-check", "sm") : i === idx ? icon("loader-circle", "sm spin") : null, L.phases[p]))),
    h("div", { class: "bar-label" }, h("b", {}, L.modelFiles), h("span", { class: "mono" }, install.total ? `${gb(install.done)} / ${gb(install.total)} · ${pct.toFixed(1)}%` : "…")),
    bar(pct, L.modelFiles),
    h("div", { class: "row spread" },
      h("span", { class: "muted mono" }, dlDone ? L.verified : install.file || "…"),
      h("span", { class: "muted" }, !dlDone && install.bps > 0 ? `${fmt(L.speed, { v: mb(install.bps) })} · ${fmt(L.eta, { t: dur(left) })}` : "")),
    install.envStarted ? h("div", { class: "bar-label" }, h("b", {}, L.phases.env), h("span", { class: "mono" }, `${gb(install.envDone)} / ~${gb(install.envTotal)} · ${envPct.toFixed(0)}%`)) : null,
    install.envStarted ? bar(envPct, L.phases.env, "env") : null,
    install.envStarted ? h("p", { class: "muted" }, envPct >= 99 ? L.envFinishing : L.envMsg) : null,
    h("details", {}, h("summary", {}, L.details), log),
    h("div", { class: "row" }, h("button", { class: "btn danger", onclick: () => invoke("cancel_install") }, icon("x"), L.cancel)));
}

let rerenderPending = false;
function rerenderProgress() {
  if (rerenderPending) return;
  rerenderPending = true;
  requestAnimationFrame(() => {
    rerenderPending = false;
    const old = document.getElementById("progress");
    if (old) old.replaceWith(progressBlock());
  });
}

async function startInstall(inWizard: boolean, id: string) {
  Object.assign(install, { id, active: true, phase: "code", done: 0, total: 0, bps: 0, file: "", log: [], error: "", envDone: 0, envTotal: 0, envStarted: false });
  const ch = new Channel<InstallEvent>();
  ch.onmessage = (ev) => {
    if (ev.event === "phase") { install.phase = ev.data.name; refresh(); }
    else if (ev.event === "progress") { Object.assign(install, ev.data); rerenderProgress(); }
    else if (ev.event === "envProgress") { install.envDone = ev.data.done; install.envTotal = ev.data.total; install.envStarted = true; rerenderProgress(); }
    else if (ev.event === "log") { install.log.push(ev.data.line); rerenderProgress(); }
    else if (ev.event === "done") { install.active = false; toast(t().doneTitle); if (inWizard) finishWizard(); else refresh(); }
    else if (ev.event === "error") { install.active = false; install.error = ev.data.message; refresh(); }
  };
  refresh();
  invoke("install_module", { id, onEvent: ch }).catch(() => {});
  function refresh() { if (inWizard) wizard(3); else go("home"); }
}

const mediaCache = new Map<string, Promise<{ icon?: string; banner?: string }>>();
function loadMedia(id: string) {
  if (!mediaCache.has(id)) mediaCache.set(id, invoke<{ icon?: string; banner?: string }>("module_media", { id }).catch(() => ({})));
  return mediaCache.get(id)!;
}

/** Controllo periodico (all'avvio e ogni 6 ore): nuovi moduli e aggiornamenti compaiono da soli. */
const seen = new Set<string>(JSON.parse(localStorage.getItem("alma.seen") || "[]"));
async function checkCatalog() {
  try {
    const mods = await invoke<ModuleInfo[]>("get_catalog");
    const L = t();
    const fresh = mods.filter((m) => !seen.has(`${m.manifest.id}@${m.manifest.version}`));
    for (const m of fresh) {
      if (m.updateAvailable) toast(fmt(L.updateToast, { name: loc(m.manifest.name), v: m.manifest.version }));
      else if (!m.installedVersion && seen.size > 0) toast(fmt(L.newToast, { name: loc(m.manifest.name) }));
      seen.add(`${m.manifest.id}@${m.manifest.version}`);
    }
    localStorage.setItem("alma.seen", JSON.stringify([...seen]));
    if (fresh.length && current === "home" && !install.active && !document.body.classList.contains("wiz")) viewHome();
  } catch { /* rete assente: si riprova al prossimo controllo */ }
}

// ---------------------------------------------------------------- viste
async function viewHome() {
  const L = t();
  const page = h("section", { class: "page" }, h("h1", {}, L.homeTitle), h("p", { class: "lead" }, L.homeLead), h("div", { class: "skeleton" }));
  main().replaceChildren(page);
  try {
    const mods = await invoke<ModuleInfo[]>("get_catalog");
    if (current !== "home") return;
    page.lastElementChild!.replaceWith(...mods.map((m) => moduleCard(m)));
  } catch (e) {
    page.lastElementChild!.replaceWith(errorBox(`${L.catalogError} (${e})`));
  }
}

async function viewPerf() {
  const L = t();
  const box = h("div", { class: "card" }, h("div", { class: "skeleton" }));
  main().replaceChildren(h("section", { class: "page" }, h("div", { class: "row spread" }, h("h1", {}, L.perfTitle),
    h("button", { class: "btn", onclick: () => { hw = null; viewPerf(); } }, icon("refresh-ccw"), L.refresh)), h("p", { class: "lead" }, L.perfLead), box));
  hw = hw ?? (await invoke<Hardware>("get_hardware"));
  box.replaceChildren(hwList(hw), h("p", { class: "muted" }, hw.os));
}

function viewSettings() {
  const L = t();
  const input = h("input", { type: "text", id: "datadir", value: settings.data_dir, "aria-describedby": "datadir-help datadir-err", spellcheck: "false" }) as HTMLInputElement;
  const err = h("p", { class: "err", id: "datadir-err", role: "alert" });
  const isAbs = (p: string) => /^[a-zA-Z]:[\\/]/.test(p) || p.startsWith("/");
  const seg = <V extends string>(label: string, vals: [V, string][], cur: V, on: (v: V) => void) =>
    h("div", { class: "field" }, h("span", { class: "muted" }, label), h("div", { class: "seg", role: "group", "aria-label": label },
      ...vals.map(([v, txt]) => h("button", { "aria-pressed": String(cur === v), onclick: async () => { on(v); } }, txt))));
  main().replaceChildren(h("section", { class: "page" }, h("h1", {}, L.setTitle),
    h("div", { class: "card stack" },
      seg(L.language, [["it", "Italiano"], ["en", "English"]], settings.lang, async (v) => { await saveSettings({ lang: v as Lang }); go("settings"); }),
      seg(L.theme, [["system", L.themeSystem], ["light", L.themeLight], ["dark", L.themeDark]], settings.theme, async (v) => { await saveSettings({ theme: v as Settings["theme"] }); go("settings"); }),
      h("div", { class: "field" }, h("label", { for: "datadir" }, L.dataDir), input, h("p", { class: "help", id: "datadir-help" }, L.dataDirHelp), err),
      h("div", { class: "row" }, h("button", { class: "btn primary", onclick: async () => {
        const v = input.value.trim();
        if (!isAbs(v)) { err.textContent = L.dataDirErr; input.focus(); return; }
        try { await saveSettings({ data_dir: v }); err.textContent = ""; toast(L.saved); } catch (e) { err.textContent = String(e); }
      } }, L.save))),
    h("div", { class: "card stack" }, h("h2", {}, L.privacyTitle), h("p", {}, L.privacy))));
}

function viewAbout() {
  const L = t();
  const row = (k: string, v: string) => h("div", { class: "kv-row" }, h("span", { class: "muted" }, k), h("span", {}, v));
  main().replaceChildren(h("section", { class: "page" }, h("h1", {}, L.aboutTitle),
    h("article", { class: "card stack" },
      h("div", { class: "about-head" }, h("img", { src: "/alma-mark.svg", alt: "", width: "48", height: "48" }),
        h("div", {}, h("h2", {}, "ALMA Hub"), h("p", { class: "muted" }, `${L.version} 1.0.0`))),
      h("div", { class: "kv" },
        row(L.authors, "Alessandro Macaluso"),
        row(L.licenseCode, "Apache License 2.0"),
        row(L.hubPurpose, L.hubPurposeText)),
      h("h3", {}, L.thirdParty),
      h("ul", { class: "credits" },
        h("li", {}, "Tauri — MIT / Apache 2.0"),
        h("li", {}, "uv (Astral) — MIT / Apache 2.0"),
        h("li", {}, "Figtree — SIL Open Font License 1.1"),
        h("li", {}, "Lucide icons — ISC"))),
    h("p", { class: "muted" }, L.modulesOwnCredits)));
}

// ---------------------------------------------------------------- avvio
window.addEventListener("DOMContentLoaded", async () => {
  settings = await invoke<Settings>("get_settings");
  setLang(settings.lang); applyTheme(); applyStatic();
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", applyTheme);
  document.querySelectorAll<HTMLButtonElement>(".nav-btn").forEach((b) => b.addEventListener("click", () => go(b.dataset.view as View)));
  if (!settings.first_run_done) wizard(1); else go("home");
  setTimeout(checkCatalog, 3000);
  setInterval(checkCatalog, 6 * 3600 * 1000);
});
