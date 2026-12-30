// RUA UI. Pages: Home, Catalog, Library, Updates, Settings and one page per
// add-on. Data comes from the Rust core (commands.rs, lib.rs). The UI never
// writes files itself: installs, uninstalls and updates are Rust commands.
//
// Manifest text is only ever set with textContent, never as HTML. The only
// innerHTML is the fixed SVG icons below.

const invoke = window.__TAURI__?.core?.invoke;

// ---------------------------------------------------------------- icons

const ICONS = {
  home: '<path d="M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6h-6v6H4a1 1 0 0 1-1-1z"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
  library: '<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>',
  trash: '<path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/>',
  download: '<path d="M12 3v12m0 0 5-5m-5 5-5-5"/><path d="M4 19h16"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
  back: '<path d="m15 18-6-6 6-6"/>',
  code: '<path d="m8 8-4 4 4 4M16 8l4 4-4 4"/>',
  chip: '<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>',
  memory: '<rect x="3" y="7" width="18" height="10" rx="2"/><path d="M7 7v10M11 7v10M15 7v10"/>',
  key: '<circle cx="8" cy="15" r="4"/><path d="m11 12 9-9m-4 4 3 3"/>',
  alert: '<path d="M12 3 2 20h20z"/><path d="M12 10v4M12 17h.01"/>',
  box: '<path d="m21 8-9-5-9 5 9 5z"/><path d="M3 8v8l9 5 9-5V8"/>',
  check: '<path d="m5 12.5 4.5 4.5L19 7.5"/>',
  cross: '<path d="M7 7l10 10M17 7 7 17"/>',
  // GitHub's mark (Octicons mark-github, MIT), filled rather than stroked
  github: '<path fill="currentColor" stroke="none" d="M10.226 17.284c-2.965-.36-5.054-2.493-5.054-5.256 0-1.123.404-2.336 1.078-3.144-.292-.741-.247-2.314.09-2.965.898-.112 2.111.36 2.83 1.01.853-.269 1.752-.404 2.853-.404 1.1 0 1.999.135 2.807.382.696-.629 1.932-1.1 2.83-.988.315.606.36 2.179.067 2.942.72.854 1.101 2 1.101 3.167 0 2.763-2.089 4.852-5.098 5.234.763.494 1.28 1.572 1.28 2.807v2.336c0 .674.561 1.056 1.235.786 4.066-1.55 7.255-5.615 7.255-10.646C23.5 6.188 18.334 1 11.978 1 5.62 1 .5 6.188.5 12.545c0 4.986 3.167 9.12 7.435 10.669.606.225 1.19-.18 1.19-.786V20.63a2.9 2.9 0 0 1-1.078.224c-1.483 0-2.359-.808-2.987-2.313-.247-.607-.517-.966-1.034-1.033-.27-.023-.359-.135-.359-.27 0-.27.45-.471.898-.471.652 0 1.213.404 1.797 1.235.45.651.921.943 1.483.943.561 0 .92-.202 1.437-.719.382-.381.674-.718.944-.943"/>',
  dot: '<circle cx="12" cy="12" r="3"/>',
  folder: '<path d="M3 6a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z"/>',
};

function icon(name) {
  const span = document.createElement("span");
  span.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">${ICONS[name] || ""}</svg>`;
  return span.firstChild;
}

// ---------------------------------------------------------------- helpers

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (v == null || v === false) continue;
    if (k === "class") node.className = v;
    else if (k === "on") for (const [ev, fn] of Object.entries(v)) node.addEventListener(ev, fn);
    else if (k === "style") Object.assign(node.style, v);
    else if (k.startsWith("data-") || k.startsWith("aria-")) node.setAttribute(k, v);
    else node[k] = v;
  }
  for (const c of children.flat(Infinity)) {
    if (c == null || c === false) continue;
    node.append(c instanceof Node ? c : document.createTextNode(String(c)));
  }
  return node;
}

async function call(cmd, args) {
  if (!invoke) throw new Error("The Rust core isn't reachable: open this in the RUA app, not a browser.");
  return invoke(cmd, args);
}

const errorText = (e) => (typeof e === "string" ? e : e?.message || String(e));
const cap = (s) => (s ? s[0].toUpperCase() + s.slice(1) : "");
const CATEGORY = { emulators: "Emulators", media: "Media", utilities: "Utilities", other: "Other" };

// ---------------------------------------------------------------- state

const state = {
  route: { page: "home" },
  history: [],
  manifests: [],
  retrobatRoot: localStorage.getItem("rua.retrobatRoot") || "",
  retrobatOk: false,
  catalog: { query: "", category: "all", noBios: false },
  // id -> what RUA installed (user\rua\installed.json)
  installed: new Map(),
  // The install running now: { id, name, kind, step, bytes, error, done }
  job: null,
  // id -> update check: "checking", or { updateAvailable, emulators: [{ id, installed, latest, error }] }
  updates: new Map(),
  // Update all: { left: [ids still to do], stop }, and id -> why its update failed
  queue: null,
  updateErrors: new Map(),
  // The add-on in Home's big box
  featured: null,
  // The add-on whose Uninstall is being confirmed
  confirmUninstall: null,
  // Its "Also delete saves" tick, kept when the page is redrawn
  deleteData: false,
  // Why RUA's record of what's installed can't be read
  recordError: null,
  // ES's "switch confirm and cancel buttons", for the pad
  padSwapped: false,
  // Where the catalog came from: { sequence, source, error }
  catalogInfo: null,
  version: "",
  // RUA's own update: { current, latest, available, url, canApply, error }
  appUpdate: null,
  // RUA updating itself: { done, total, error }
  appJob: null,
  // Whether the Control Center is on, and what the last change of it said
  centerOn: false,
  centerNote: null,
  // The screenshot picked on an add-on's page
  shot: { id: null, at: 0 },
};

// Part of RUA rather than an add-on to install, but listed with them. Shaped
// like a manifest, so the cards, art, search and filters take it as one.
const CENTER = {
  id: "control-center",
  name: "Control Center",
  category: "utilities",
  subcategory: "in-game panel",
  status: "experimental",
  description: "A panel over any running game: go back to it, take a screenshot, change the volume, read the manual or map, or quit. The game is paused while it's open.",
  warnings: [],
  retrobat: { systemId: "control-center", romExtensions: [], emulators: [] },
};
const catalogItems = () => [...state.manifests, CENTER];
// An installed add-on that has left the catalog still has its page, to uninstall it
const inCatalog = (id) => state.manifests.some((x) => x.id === id);
const findAddon = (id) => state.manifests.find((x) => x.id === id) || state.installed.get(id)?.manifest;

// ---- the catalog and RUA's own updates ----

async function loadCatalog() {
  try {
    const c = await call("load_catalog", { retrobatRoot: state.retrobatOk ? state.retrobatRoot : null });
    if (c.manifests.length) state.manifests = c.manifests;
    state.catalogInfo = { sequence: c.sequence, source: c.source, error: c.error };
  } catch (e) {
    state.catalogInfo = { error: errorText(e) };
  }
  render();
  // Against the catalog just loaded, for the badges and the sidebar's count
  checkAllUpdates({ force: true });
}

async function checkAppUpdate() {
  // A new check starts over: an earlier failed update's message goes
  if (state.appJob?.error) state.appJob = null;
  state.appUpdate = "checking";
  drawAppUpdate();
  try {
    state.appUpdate = await call("check_app_update");
  } catch (e) {
    state.appUpdate = { available: false, error: errorText(e) };
  }
  drawAppUpdate();
  if (state.route.page === "settings") render();
}

window.__TAURI__?.event?.listen("rua-selfupdate", ({ payload: p }) => {
  if (p.kind === "bytes" && state.appJob) {
    state.appJob.done = p.done;
    state.appJob.total = p.total;
    drawAppUpdate();
  }
});

async function updateApp() {
  if (state.appJob && !state.appJob.error) return;
  state.appJob = { done: 0, total: null, error: null };
  drawAppUpdate();
  try {
    // RUA closes and the new one opens when this works
    await call("apply_app_update");
  } catch (e) {
    state.appJob.error = errorText(e);
    drawAppUpdate();
  }
}

// The box above the RetroBat chip, shown when a newer RUA is out
function drawAppUpdate() {
  const box = document.getElementById("app-update");
  const u = state.appUpdate;
  const j = state.appJob;
  if (!u || u === "checking" || !u.available) {
    box.replaceChildren();
    return;
  }
  const pct = j?.total ? Math.round((j.done / j.total) * 100) : null;
  box.replaceChildren(el("div", { class: "app-update" },
    el("strong", {}, `RUA ${u.latest} is out`),
    j && !j.error
      ? el("div", {}, el("div", { class: "bar" }, el("span", { style: { width: `${pct ?? 0}%` } })),
        el("small", {}, pct === null ? "Starting…" : pct < 100 ? `Downloading · ${pct}%` : "Checking and restarting…"))
      : el("div", { class: "row" },
        u.canApply
          ? el("button", { class: "btn primary", type: "button", on: { click: updateApp } }, icon("download"), "Update RUA")
          : el("small", {}, "Download it from GitHub: this RUA isn't in a RetroBat folder, so it can't update itself.")),
    j?.error && el("small", { class: "bad" }, j.error)));
}

const builtin = (m) => !!m.retrobat.builtinSystem;
// One more emulator for a system RetroBat already has (Riverhorse)
const extend = (m) => !!m.retrobat.extendsSystem;
// An app (Stremio, Nuvio) rather than emulators: one entry, no games
const isApp = (m) => m.retrobat.emulators.some((e) => e.app);

async function checkUpdates(m, { force = false } = {}) {
  if (!state.retrobatOk || !state.installed.has(m.id) || !inCatalog(m.id)) return;
  if (!force && state.updates.has(m.id)) return;
  // A newer check of the same add-on has the last word
  const check = Symbol();
  checking.set(m.id, check);
  state.updates.set(m.id, "checking");
  let result;
  try {
    result = await call("check_updates", { retrobatRoot: state.retrobatRoot, manifestJson: JSON.stringify(m) });
  } catch (e) {
    result = { updateAvailable: false, emulators: [], error: errorText(e) };
  }
  if (checking.get(m.id) !== check) return;
  state.updates.set(m.id, result);
  renderSoon();
}
const checking = new Map();

function checkAllUpdates(options) {
  for (const id of state.installed.keys()) {
    const m = findAddon(id);
    if (m) checkUpdates(m, options);
  }
  renderSoon();
}

// Several checks can end together: one redraw for them
let renderTimer = 0;
function renderSoon() {
  clearTimeout(renderTimer);
  renderTimer = setTimeout(render, 120);
}

const hasUpdate = (id) => state.installed.has(id) && !!state.updates.get(id)?.updateAvailable;
const updatable = () => [...state.installed.keys()].filter((id) => hasUpdate(id) && inCatalog(id));
// Something is being installed, updated or removed, or is about to be
const working = () => !!state.queue || !!(state.job && !state.job.done);

// One after the other. Cancelling one stops the rest; a failed one doesn't.
async function updateAll() {
  if (working()) return;
  state.queue = { left: updatable(), stop: false };
  state.updateErrors.clear();
  try {
    while (state.queue.left.length && !state.queue.stop) {
      const m = findAddon(state.queue.left.shift());
      if (!m) continue;
      await startInstall(m, { queued: true });
      if (state.job.cancelled) break;
    }
  } finally {
    state.queue = null;
    render();
  }
}

async function startUninstall(m, deleteData) {
  if (working()) return;
  state.confirmUninstall = null;
  state.job = { id: m.id, name: m.name, kind: "uninstall", step: `Removing ${m.name}…`, bytes: null, error: null, done: false };
  render();
  try {
    await call("uninstall_addon", { retrobatRoot: state.retrobatRoot, addonId: m.id, deleteData });
    state.job.done = true;
    const refreshed = !builtin(m) && await call("refresh_emulation_station", { retrobatRoot: state.retrobatRoot }).catch(() => false);
    state.job.step = builtin(m)
      ? `${m.name} is uninstalled. RetroBat's ${m.retrobat.systemId} system is still there, without these emulators.`
      : extend(m) ? `${m.name} is uninstalled. Games that used it go back to RetroBat's own emulators${refreshed ? "" : " when RetroBat next starts"}.`
      : `${m.name} is uninstalled${refreshed ? (isApp(m) ? " and gone from RetroBat's menu" : ", and RetroBat has dropped " + theSystems(m)) : ""}.${isApp(m) ? "" : ` Your games in ${romsFolders(m)} are still there.`}`;
  } catch (e) {
    state.job.done = true;
    state.job.error = errorText(e);
  }
  state.updates.delete(m.id);
  state.updateErrors.delete(m.id);
  await loadInstalled();
  render();
}

async function syncBios(m, button, refresh) {
  button.disabled = true;
  try {
    const n = await call("sync_bios_files", { retrobatRoot: state.retrobatRoot, addonId: m.id });
    button.textContent = n ? `Copied ${n} file${n === 1 ? "" : "s"}` : "Already up to date";
  } catch (e) {
    button.textContent = errorText(e);
  }
  setTimeout(() => (refresh ? refresh() : render()), 2000);
}

// ---- installing ----

async function loadInstalled() {
  // Swapped in at the end, so a redraw meanwhile doesn't show it all as gone
  const installed = new Map();
  let centerOn = false;
  let recordError = null;
  if (state.retrobatOk) {
    state.padSwapped = await call("pad_buttons_swapped", { retrobatRoot: state.retrobatRoot }).catch(() => false);
    centerOn = await call("control_center_on", { retrobatRoot: state.retrobatRoot }).catch(() => false);
    try {
      const s = await call("installed_addons", { retrobatRoot: state.retrobatRoot });
      for (const a of s.addons) installed.set(a.manifest.id, a);
    } catch (e) {
      recordError = errorText(e);
    }
  }
  Object.assign(state, { installed, centerOn, recordError });
}

function recordPanel() {
  return state.recordError && el("div", { class: "panel job failed" },
    el("h3", {}, "RUA can't tell what's installed"),
    el("p", { class: "bad" }, state.recordError),
    el("p", { class: "note" }, "Your add-ons and games still run. To start over, delete that file and install your add-ons again: their saves and settings stay."));
}

window.__TAURI__?.event?.listen("rua-install", ({ payload: p }) => {
  if (!state.job) return;
  if (p.kind === "step") {
    state.job.step = p.detail;
    state.job.phase = p.step;
    if (p.step !== "downloading") state.job.bytes = null;
  } else if (p.kind === "bytes") {
    state.job.bytes = p;
  }
  drawJob();
});

async function startInstall(m, { queued = false } = {}) {
  if (queued ? state.job && !state.job.done : working()) return;
  state.updateErrors.delete(m.id);
  // Only its settings are newer: no need to download the emulators again
  const settingsOnly = !!state.updates.get(m.id)?.settingsOnly;
  state.confirmUninstall = null;
  state.job = { id: m.id, name: m.name, from: state.route.page, kind: "install", step: "Starting…", bytes: null, error: null, done: false };
  render();
  try {
    await call(settingsOnly ? "refresh_addon" : "install_addon", { retrobatRoot: state.retrobatRoot, manifestJson: JSON.stringify(m) });
    state.job.done = true;
    const refreshed = !builtin(m) && await call("refresh_emulation_station", { retrobatRoot: state.retrobatRoot }).catch(() => false);
    state.job.step = settingsOnly ? `${m.name} has its newest settings.`
      : builtin(m)
      ? `${m.name} is installed. RetroBat's ${m.retrobat.systemId} system can run games with ${m.retrobat.emulators.map((e) => e.name).join(" and ")} now.`
      : extend(m) ? `${m.name} is installed. Pick it in RetroBat${refreshed ? "" : " the next time it starts"}: the ${systemLabel(m)} system's or a game's advanced options, under Emulator.`
      : refreshed ? `${m.name} is installed, and RetroBat is showing ${theSystems(m)} now.`
      : `${m.name} is installed. Start RetroBat to see ${theSystems(m)}.`;
  } catch (e) {
    state.job.done = true;
    if (errorText(e) === "cancelled") {
      state.job.cancelled = true;
      state.job.step = "Nothing was changed.";
    } else {
      state.job.error = errorText(e);
      state.updateErrors.set(m.id, state.job.error);
    }
  }
  state.updates.delete(m.id);
  await loadInstalled();
  render();
  checkUpdates(m);
}

const mb = (n) => `${(n / 1048576).toFixed(n < 10 * 1048576 ? 1 : 0)} MB`;

// The install panel, drawn in place so progress doesn't redraw the page
let jobEl = null;
function jobPanel(m) {
  if (!state.job || state.job.id !== m.id) return null;
  // The button stays the same one while the progress is redrawn, or a click
  // on it could be lost
  const cancel = el("button", { class: "btn", type: "button", hidden: true, on: { click: () => {
    state.job.cancelling = true;
    if (state.queue) state.queue.stop = true;
    drawJob();
    call("cancel_install").catch(() => {});
  } } }, "Cancel");
  jobEl = el("div", { class: "panel job" }, el("div"), cancel);
  drawJob();
  return jobEl;
}

function drawJob() {
  const j = state.job;
  if (!jobEl || !j) return;
  const b = j.bytes;
  const pct = b && b.total ? Math.min(100, Math.round((b.done / b.total) * 100)) : null;
  jobEl.className = "panel job" + (j.error ? " failed" : j.done ? " ok" : "");
  const [body, cancel] = jobEl.children;
  // Once the files are being put in place it finishes
  const wasHidden = cancel.hidden;
  cancel.hidden = j.done || j.kind !== "install" || !["finding", "downloading", "unzipping"].includes(j.phase);
  // Within a pad's reach at once: an install can take only seconds
  if (wasHidden && !cancel.hidden && usingPad()) cancel.focus({ preventScroll: true });
  cancel.disabled = !!j.cancelling;
  cancel.textContent = j.cancelling ? "Cancelling…" : "Cancel";
  body.replaceChildren(...[
    el("h3", {}, j.kind === "uninstall"
      ? (j.error ? "Uninstall failed" : j.done ? "Uninstalled" : `Uninstalling ${j.name}`)
      : (j.error ? "Install failed" : j.cancelled ? "Cancelled" : j.done ? "Installed" : `Installing ${j.name}`)),
    el("p", { class: j.error ? "bad" : "" }, j.error || j.step),
    !j.done && b && el("div", { class: "bar" }, el("span", { style: { width: `${pct ?? 0}%` } })),
    !j.done && b && el("p", { class: "note" }, b.total ? `${mb(b.done)} of ${mb(b.total)} · ${pct}%` : mb(b.done)),
  ].filter(Boolean));
}

const mainEl = document.getElementById("main");

function go(route, { remember = true } = {}) {
  if (remember) state.history.push({ ...state.route, focus: rememberFocus(), scroll: mainEl.scrollTop });
  state.route = route;
  render();
  mainEl.scrollTop = 0;
}

function back() {
  const { focus, scroll = 0, ...route } = state.history.pop() || { page: "home" };
  state.route = route;
  render();
  // Where the player was on that page
  mainEl.scrollTop = scroll;
  if (usingPad() && focus) {
    document.activeElement?.blur();
    restoreFocus(focus, true);
  }
}

// ---------------------------------------------------------------- generated art
// An add-on can bring several systems (an arcade loader's, one per board)
const systemsOf = (m) => [m.retrobat.systemId, ...(m.retrobat.moreSystems || []).map((s) => s.systemId)];
const systemLabel = (m) => isApp(m) || extend(m) ? m.retrobat.systemName : systemsOf(m).length > 1 ? `${systemsOf(m).length} systems` : m.retrobat.systemId;
const theSystems = (m) => isApp(m) ? `it in the ${m.retrobat.systemName} system` : systemsOf(m).length > 1 ? `its ${systemsOf(m).length} systems` : `the ${m.retrobat.systemId} system`;
const romsFolders = (m) => systemsOf(m).length > 1 ? "the roms folders" : `roms\\${m.retrobat.systemId}`;

// Systems with art of their own get their official logo (ui/logos, taken
// from RetroBat themes) centred on their own colours. Any other add-on gets a
// colour from its id and its system id as a big watermark.

const SYSTEM_ART = {
  // Nintendo red
  switch: { logo: true, tint: ["#e60012", "#ff4d3a"], bg: "radial-gradient(120% 70% at 50% 38%, #ff2a36 0%, #e60012 38%, #8c000b 78%, #3d0006 100%)" },
  // the console's charcoal, with a red glow
  switch2: { logo: true, tint: ["#e60012", "#5b5f6b"], bg: "radial-gradient(110% 65% at 50% 38%, #4a4d55 0%, #2a2c31 42%, #141518 80%, #0a0a0c 100%), #141518", glow: "#e6001240" },
  // PlayStation blue
  ps5: { logo: true, tint: ["#0070d1", "#2f8fff"], bg: "radial-gradient(120% 70% at 50% 38%, #2f8fff 0%, #0070d1 36%, #003791 74%, #00133a 100%)" },
  // add-ons with many arcade systems: teal, with a joystick of RUA's own
  // RUA's own orange and violet
  "control-center": { logo: true, tint: ["#ff8a2b", "#7c3aed"], bg: "radial-gradient(120% 70% at 50% 38%, #ff8a2b 0%, #c2410c 36%, #5b21b6 78%, #1e0b3a 100%)" },
  // its own violet
  riverhorse: { logo: true, color: true, file: "riverhorse.png", tint: ["#8b5cf6", "#5b3fd6"], bg: "radial-gradient(120% 70% at 50% 38%, #5b3fb8 0%, #38257a 38%, #1b1240 78%, #0c0820 100%)" },
  // Media apps, in their own logos' colours
  stremio: { logo: true, color: true, tint: ["#7b5bf5", "#1155d9"], bg: "radial-gradient(120% 70% at 50% 38%, #4b3aa8 0%, #2a2166 38%, #151233 78%, #0a0918 100%)" },
  nuvio: { logo: true, color: true, file: "nuvio.png", tint: ["#b14cf0", "#35c3e8"], bg: "radial-gradient(120% 70% at 50% 38%, #3d1f63 0%, #24123f 40%, #110a20 78%, #07050d 100%)" },
  arcade: { logo: true, tint: ["#14b8a6", "#7c3aed"], bg: "radial-gradient(120% 70% at 50% 38%, #1fb8a5 0%, #0f766e 38%, #1e2a63 78%, #0b0a24 100%)" },
};

const artId = (m) => isApp(m) || extend(m) ? m.id : systemsOf(m).length > 1 ? m.subcategory : m.retrobat.systemId;

function artMark(m, backdrop) {
  const id = artId(m);
  const text = () => el("div", {
    class: "art-system",
    // fit the system name on one line of a poster (about 140px wide)
    style: backdrop ? null : { fontSize: `${Math.min(46, Math.floor(220 / Math.max(id.length, 1)))}px` },
  }, id);
  if (!SYSTEM_ART[id]?.logo) return text();
  const img = el("img", { class: SYSTEM_ART[id].color ? "art-logo own" : "art-logo", src: `logos/${SYSTEM_ART[id].file || `${id}.svg`}`, alt: "", draggable: false });
  img.addEventListener("error", () => img.replaceWith(text()), { once: true });
  return img;
}

function hue(id) {
  let h = 0;
  for (const ch of id) h = (h * 31 + ch.charCodeAt(0)) % 360;
  return h;
}

function art(m, { backdrop = false } = {}) {
  const own = SYSTEM_ART[artId(m)];
  const h = hue(m.id);
  const node = el("div", {
    class: (backdrop ? "art backdrop" : "art") + (own ? " themed" : ""),
    style: {
      background: own ? own.bg
        : `linear-gradient(155deg, hsl(${h} 70% 38%), hsl(${(h + 45) % 360} 75% 16%) 70%, hsl(${(h + 70) % 360} 60% 9%))`,
    },
  },
    artMark(m, backdrop));
  if (own?.glow) node.style.setProperty("--glow", own.glow);
  node.style.setProperty("--tint", own ? own.tint[0] : `hsl(${h} 75% 50%)`);
  return node;
}

// ---------------------------------------------------------------- RetroBat folder

async function checkRetroBat() {
  if (!state.retrobatRoot) state.retrobatOk = false;
  else {
    try {
      state.retrobatOk = await call("detect_retrobat_install", { path: state.retrobatRoot });
    } catch {
      state.retrobatOk = false;
    }
  }
  const chip = document.getElementById("retrobat-chip");
  chip.className = "chip-status" + (state.retrobatRoot ? (state.retrobatOk ? " ok" : " bad") : "");
  document.getElementById("retrobat-text").textContent = !state.retrobatRoot
    ? "RetroBat not set"
    : state.retrobatOk ? `RetroBat · ${state.retrobatRoot}` : "RetroBat not found";
  chip.title = state.retrobatRoot || "Set your RetroBat folder in Settings";
  // only worth showing when something is wrong: RUA finds its own RetroBat
  chip.hidden = state.retrobatOk;
}

// ---------------------------------------------------------------- pieces

// Under a poster: what runs the games
const posterLine = (m) => m === CENTER ? `Built into RUA · ${state.centerOn ? "On" : "Off"}`
  : isApp(m) ? `${cap(m.subcategory)} app`
  : systemsOf(m).length > 1 ? systemLabel(m)
  : extend(m) ? `${systemLabel(m)} emulator`
  : m.retrobat.emulators.map((e) => e.name).join(", ");

// "Update" when there's a newer version, else a tick when it's installed
function badge(m) {
  if (hasUpdate(m.id)) return el("span", { class: "badge update" }, icon("download"), "Update");
  if (m.status === "deprecated") return el("span", { class: "badge old" }, "Deprecated");
  return state.installed.has(m.id) && el("span", { class: "badge have", title: "Installed", "aria-label": "Installed" }, icon("check"));
}

function posterCard(m) {
  const cover = art(m);
  cover.classList.add("cover");
  cover.append(...[badge(m)].filter(Boolean));
  return el("button", {
    class: "poster",
    type: "button",
    title: m.name,
    on: { click: () => {
      if (m === CENTER) { state.centerNote = null; go({ page: "center" }); } else openAddon(m);
    } },
  },
    cover,
    el("span", { class: "p-name" }, m.name),
    el("span", { class: "p-sub" }, posterLine(m)));
}

const openAddon = (m) => go({ page: "addon", id: m.id, tab: "overview" });

// The small poster in Library's and Updates' rows
function thumb(m) {
  const node = art(m);
  node.classList.add("thumb");
  return node;
}

// What the PC and the player need for it
function needsTags(m) {
  const r = m.requirements || {};
  return [
    m.status === "deprecated" && el("span", { class: "tag old" }, "Deprecated"),
    r.minRamGb && el("span", { class: "tag" }, icon("memory"), `${r.minRamGb} GB RAM`),
    r.minVramGb && el("span", { class: "tag" }, icon("chip"), `${r.minVramGb} GB VRAM`),
    m.retrobat.requiresBios && el("span", { class: "tag" }, icon("key"), "Your own BIOS / keys"),
  ].filter(Boolean);
}

function emptyState(iconName, title, text, action) {
  return el("div", { class: "empty" },
    el("div", {}, icon(iconName), el("strong", {}, title), el("span", {}, text),
      action && el("div", { style: { marginTop: "16px" } }, action)));
}

function sectionHead(title, onAll) {
  return el("div", { class: "section-head" },
    el("h2", {}, title),
    onAll && el("button", { class: "link", type: "button", on: { click: onAll } }, "See all"));
}

// ---------------------------------------------------------------- pages

// Home's big box: a waiting update first, then something not installed yet.
// It stays put while the player is on it, so a click can't land on another one.
function pickFeatured() {
  const now = findAddon(state.featured);
  const box = mainEl.querySelector(".hero");
  if (now && box?.matches(":hover, :focus-within")) return now;
  const pick = findAddon(updatable()[0]) || state.manifests.find((m) => !state.installed.has(m.id)) || state.manifests[0];
  state.featured = pick?.id;
  return pick;
}

function homePage() {
  const featured = pickFeatured();
  const out = [];

  if (featured) {
    // the system's logo shows big on the right of the backdrop, no poster
    out.push(el("section", { class: "hero" },
      art(featured, { backdrop: true }),
      el("div", { class: "hero-body" },
        el("span", { class: "eyebrow" }, el("span", { class: "pulse" }),
          `${hasUpdate(featured.id) ? "Update ready" : "Featured"} · ${CATEGORY[featured.category]}`),
        el("h1", { class: "hero-title" }, featured.name),
        el("p", { class: "hero-desc" }, featured.description || featured.warnings[0] || ""),
        el("div", { class: "hero-actions" },
          heroInstallButton(featured),
          el("button", {
            class: "btn big", type: "button",
            on: { click: () => openAddon(featured) },
          }, "Details")))));
  }

  if (!state.retrobatOk) {
    out.push(el("div", { class: "panel", style: { marginTop: "18px", display: "flex", alignItems: "center", gap: "16px" } },
      icon("folder"),
      el("div", { style: { flex: "1" } },
        el("h3", { style: { margin: "0 0 2px" } }, "Connect your RetroBat"),
        el("span", { class: "note" }, "RUA installs next to RetroBat, never inside its system folder. Point it at your RetroBat folder to install add-ons.")),
      el("button", { class: "btn primary", type: "button", on: { click: () => go({ page: "settings" }) } }, "Set folder")));
  }

  out.push(
    sectionHead("Add-ons", () => { state.catalog.category = "all"; go({ page: "catalog" }); }),
    el("div", { class: "grid" }, catalogItems().map(posterCard)));

  if (!state.manifests.length) out.push(emptyState("box", "No add-ons yet", "The catalog is empty."));
  return out;
}

function catalogPage() {
  const c = state.catalog;
  const results = el("div");
  const count = el("div", { class: "result-count" });

  const refresh = () => {
    const q = c.query.trim().toLowerCase();
    const list = catalogItems().filter((m) =>
      (c.category === "all" || m.category === c.category) &&
      (!c.noBios || !m.retrobat.requiresBios) &&
      (!q || [m.name, m.id, m.subcategory, ...systemsOf(m), ...(m.retrobat.moreSystems || []).map((s) => s.name), m.description || ""].some((s) => s.toLowerCase().includes(q))));
    list.sort((a, b) => a.name.localeCompare(b.name));
    count.textContent = `${list.length} add-on${list.length === 1 ? "" : "s"}`;
    const grid = (items) => el("div", { class: "grid" }, items.map(posterCard));
    // All: a section for each category that has something. One category: just its own.
    if (list.length && c.category === "all") {
      results.replaceChildren(...Object.entries(CATEGORY).flatMap(([key, title]) => {
        const items = list.filter((m) => m.category === key);
        return items.length ? [sectionHead(title), grid(items)] : [];
      }));
    } else if (list.length) results.replaceChildren(grid(list));
    else if (!catalogItems().some((m) => c.category === "all" || m.category === c.category)) {
      results.replaceChildren(emptyState("box", "Nothing here yet", `There are no ${CATEGORY[c.category] || ""} add-ons yet.`));
    } else results.replaceChildren(emptyState("search", "Nothing matches", "Try another search or filter."));
  };

  // Only the categories that have something
  const seg = el("div", { class: "seg" });
  const drawSeg = () => seg.replaceChildren(...[["all", "All"], ...Object.entries(CATEGORY)]
    .filter(([key]) => key === "all" || catalogItems().some((m) => m.category === key))
    .map(([key, label]) => el("button", {
      type: "button", class: c.category === key ? "on" : "",
      on: { click: () => { c.category = key; drawSeg(); refresh(); } },
    }, label)));
  drawSeg();

  const toggle = (label, key) => {
    const input = el("input", { type: "checkbox", checked: c[key], on: { change: () => { c[key] = input.checked; refresh(); } } });
    return el("label", { class: "toggle" }, input, el("span", { class: "knob" }), label);
  };

  const search = el("input", {
    type: "search", placeholder: "Search add-ons, systems or emulators", value: c.query, spellcheck: false,
    on: { input: () => { c.query = search.value; refresh(); } },
  });

  const out = [
    el("h1", { class: "page-title" }, "Catalog"),
    el("p", { class: "page-sub" }, "Every add-on installs next to RetroBat, never inside its system folder. You bring your own BIOS, keys and games."),
    el("div", { class: "filters" },
      el("label", { class: "search" }, icon("search"), search),
      seg,
      toggle("No BIOS needed", "noBios")),
    count,
    results,
  ];
  refresh();
  // Not with a pad: it would jump away from where the player is.
  // Only when the page opens: a redraw keeps the focus where it was
  if (!usingPad() && lastPageKey !== "catalog") setTimeout(() => search.focus(), 0);
  return out;
}

// Pictures of an add-on's own screens, in ui/shots. An add-on without any just
// has no gallery.
const SHOTS = {
  openarcadeloader: [
    ["openarcadeloader-controls", "Each game's controls: pad, wheel, light gun or keyboard"],
    ["openarcadeloader-games", "The games Open Arcade Loader knows"],
  ],
  riverhorse: [["riverhorse-options", "Picked for one game in RetroBat, with its options"]],
  ps5: [["kytyps5-settings", "KytyPS5: settings"]],
  switch: [
    ["eden-graphics", "Eden: graphics settings"],
    ["ryujinx-settings", "Ryujinx: settings"],
    ["eden-library", "Eden: before any games are added"],
  ],
  switch2: [
    ["lichii-settings", "Lichii: quick settings"],
    ["eglantine-graphics", "Eglantine: graphics settings"],
    ["lichii-library", "Lichii: before any games are added"],
  ],
  stremio: [["stremio", "Stremio's home, without an account"]],
  nuvio: [["nuvio", "Nuvio's home"]],
  "control-center": [["control-center", "The panel, over a made-up game"]],
};
const shotUrl = (file) => `shots/${file}.jpg`;

// One big picture, with small ones to pick from; a click on it opens it larger
function shotsPanel(m) {
  const shots = SHOTS[m.id];
  if (!shots) return null;
  // Remembered, as an install redraws the page
  let at = state.shot.id === m.id ? state.shot.at : 0;
  const img = el("img");
  const caption = el("p", { class: "note shot-caption" });
  const thumbs = shots.map(([file, text], i) => el("button", {
    type: "button", title: text, "aria-label": text, on: { click: () => show(i) },
  }, el("img", { src: shotUrl(file), alt: "" })));
  const show = (i) => {
    at = i;
    state.shot = { id: m.id, at };
    img.src = shotUrl(shots[at][0]);
    img.alt = caption.textContent = shots[at][1];
    thumbs.forEach((t, n) => t.classList.toggle("on", n === at));
  };
  show(at);
  return el("div", { class: "panel shots" },
    el("h3", {}, "Screenshots"),
    el("button", { class: "shot", type: "button", title: "See it larger", on: { click: () => openShots(shots, at, show) } }, img),
    caption,
    shots.length > 1 && el("div", { class: "shot-thumbs" }, thumbs));
}

function openShots(shots, at, picked) {
  const img = el("img");
  const caption = el("p");
  const show = (i) => {
    at = (i + shots.length) % shots.length;
    img.src = shotUrl(shots[at][0]);
    img.alt = shots[at][1];
    caption.textContent = shots.length > 1 ? `${shots[at][1]} (${at + 1} of ${shots.length})` : shots[at][1];
  };
  show(at);
  const done = () => {
    if (!box.isConnected) return;
    box.close();
    box.remove();
    picked(at);
  };
  const box = el("dialog", { class: "shot-box", on: {
    click: done,
    close: done,
    keydown: (e) => {
      if (e.key === "ArrowRight") show(at + 1);
      else if (e.key === "ArrowLeft") show(at - 1);
      else if (e.key === "Escape") {
        // Only closes the picture: on the page, Escape goes back
        e.preventDefault();
        e.stopPropagation();
        done();
      }
    },
  } }, img, caption);
  document.body.append(box);
  box.showModal();
}

// The Control Center's own page: it's part of RUA, so it's turned on and off
// here rather than installed
function centerPage() {
  const m = CENTER;
  const poster = art(m);
  poster.classList.add("hero-poster");
  const on = state.centerOn;

  const change = async (ev) => {
    ev.currentTarget.disabled = true;
    state.centerNote = null;
    try {
      state.centerOn = await call("set_control_center", { retrobatRoot: state.retrobatRoot, on: !on });
      state.centerNote = { text: state.centerOn ? "It's on. It's there the next time you start RetroBat." : "It's off, and RetroBat's own panel is as it was." };
    } catch (e) {
      state.centerNote = { bad: true, text: `Couldn't change it: ${errorText(e)}. If you opened RUA from RetroBat, close both and start RUA.exe from emulators\\rua.` };
    }
    render();
  };
  const cta = !state.retrobatOk
    ? el("button", { class: "btn primary big", type: "button", on: { click: () => go({ page: "settings" }) } }, icon("folder"), "Connect RetroBat")
    : el("div", { class: "cta-stack" },
      el("button", { class: `btn big ${on ? "danger" : "primary"}`, type: "button", on: { click: change } }, icon(on ? "cross" : "check"), on ? "Turn off" : "Turn on"),
      el("small", { class: on ? "note good" : "note" }, on ? "It's on" : "It's off"),
      el("small", { class: "note" }, "RetroBat must be closed to change it"));

  const list = (items) => el("dl", { class: "facts" }, items.map(([k, v]) => el("div", {}, el("dt", {}, k), el("dd", {}, v))));
  return [
    el("section", { class: "detail-hero" },
      art(m, { backdrop: true }),
      el("button", { class: "btn back", type: "button", on: { click: back } }, icon("back"), "Back"),
      el("div", { class: "detail-head" },
        poster,
        el("div", { class: "detail-info" },
          el("span", { class: "eyebrow" }, el("span", { class: "pulse" }), `${CATEGORY[m.category]} · built into RUA`),
          el("h1", { class: "detail-title" }, m.name),
          el("p", { class: "meta" }, "Works on every RetroBat system")),
        el("div", { class: "detail-cta" }, cta))),
    el("div", { class: "detail-body", style: { marginTop: "18px" } },
      el("div", {},
        state.centerNote && el("div", { class: "panel" }, el("p", { class: state.centerNote.bad ? "bad" : "note good", style: { margin: "0" } }, state.centerNote.text)),
        el("div", { class: "panel" },
          el("h3", {}, "About"),
          el("p", {}, m.description),
          el("p", { class: "note" }, "It takes the place of RetroBat's own in-game panel while it's on. Turning it off puts RetroBat's setting back.")),
        shotsPanel(m),
        el("div", { class: "panel" },
          el("h3", {}, "Good to know"),
          el("ul", { class: "warn-list" }, [
            "In an online game, the others may see you disconnect while the panel is open.",
            "It can't pause or close an emulator that runs as administrator.",
          ].map((w) => el("li", {}, icon("alert"), el("span", {}, w)))))),
      el("aside", { class: "panel" },
        el("h3", {}, "Open it in a game"),
        list([["Controller", "Select + B"], ["Keyboard", "Ctrl + F12"]]),
        el("h3", { style: { marginTop: "18px" } }, "What's in it"),
        list([["Game", "Back, screenshot, quit"], ["Sound", "Volume, mute"], ["If the game has them", "Manual, map"]]))),
  ];
}

function addonPage(route) {
  const m = findAddon(route.id);
  if (!m) return [emptyState("box", "Add-on not found", "It may have been removed from the catalog.")];

  const poster = art(m);
  poster.classList.add("hero-poster");
  const setTab = (tab) => go({ ...route, tab }, { remember: false });

  const hero = el("section", { class: "detail-hero" },
    art(m, { backdrop: true }),
    el("button", { class: "btn back", type: "button", on: { click: back } }, icon("back"), "Back"),
    el("div", { class: "detail-head" },
      poster,
      el("div", { class: "detail-info" },
        el("span", { class: "eyebrow" }, el("span", { class: "pulse" }),
          CATEGORY[m.category]),
        el("h1", { class: "detail-title" }, m.name),
        el("p", { class: "meta" }, posterLine(m)),
        needsTags(m).length > 0 && el("div", { class: "tags" }, needsTags(m))),
      el("div", { class: "detail-cta" }, installButton(m, setTab))));

  const tabs = el("div", { class: "tabs" },
    [["overview", "Overview"], ["changes", "What it changes"]].map(([key, label]) =>
      el("button", { type: "button", class: route.tab === key ? "on" : "", on: { click: () => setTab(key) } }, label)));

  const left = el("div");
  if (route.tab === "changes") left.append(...planTab(m), ...sidecarTab(m));
  else left.append(...overviewTab(m).filter(Boolean));

  const facts = [
    [systemsOf(m).length > 1 ? "Systems" : "System", isApp(m) || extend(m) ? systemLabel(m) : systemsOf(m).join(", ")],
    !isApp(m) && ["ROM types", m.retrobat.romExtensions.join(" ")],
    isApp(m) && ["Close it", "Hold Select + Start"],
    ["Add-on version", m.version],
  ].filter(Boolean);

  const right = el("aside", { class: "panel" },
    el("dl", { class: "facts" }, facts.map(([k, v]) => el("div", {}, el("dt", {}, k), el("dd", {}, v)))));

  return [hero, tabs, el("div", { class: "detail-body" }, left, right)];
}

// Home's featured add-on: the same Install / Update / Reinstall as its page,
// which it opens so the progress shows there
function heroInstallButton(m) {
  if (!state.retrobatOk) {
    return el("button", { class: "btn primary big", type: "button", on: { click: () => go({ page: "settings" }) } },
      icon("folder"), "Connect RetroBat");
  }
  const { busy, label } = installState(m);
  return el("button", {
    class: "btn primary big", type: "button", disabled: busy,
    on: { click: () => { go({ page: "addon", id: m.id, tab: "overview" }); startInstall(m); } },
  }, icon("download"), label);
}

// What the main button says for an add-on: Install, Update or Reinstall
function installState(m) {
  const busy = working();
  const mine = state.job && !state.job.done && state.job.id === m.id;
  const have = state.installed.get(m.id);
  if (have) checkUpdates(m);
  const u = state.updates.get(m.id);
  const update = have && u && u !== "checking" && u.updateAvailable;
  const label = mine ? (state.job.kind === "uninstall" ? "Uninstalling…" : "Installing…")
    : !have ? "Install" : update ? "Update" : "Reinstall";
  return { busy, have, u, update, label };
}

function installButton(m, setTab) {
  if (!state.retrobatOk) {
    return el("button", { class: "btn primary big", type: "button", on: { click: () => go({ page: "settings" }) } },
      icon("folder"), "Connect RetroBat");
  }
  const { busy, have, u, update, label } = installState(m);
  const listed = inCatalog(m.id);
  const status = !have ? null
    : !listed ? "No longer in RUA's catalog"
    : u === "checking" || !u ? "Checking for updates…"
    : u.error ? `Couldn't check for updates: ${u.error}`
    : u.settingsOnly ? "New settings for it, without a download"
    : update && !u.emulators.some((e) => e.latest && e.latest !== e.installed) ? "It has changed: install it again"
    : update ? `New: ${u.emulators.filter((e) => e.latest && e.latest !== e.installed).map((e) => withVersion(m, e.id, e.latest)).join(", ")}`
    : u.emulators.some((e) => e.error) ? "Couldn't check every emulator for updates"
    : "Up to date";
  return el("div", { class: "cta-stack" },
    keysHint(m, setTab),
    listed && el("button", {
      class: "btn primary big", type: "button", disabled: busy,
      on: { click: () => { setTab("overview"); startInstall(m); } },
    }, icon("download"), label),
    have && el("small", { class: "note" }, `Installed: ${have.emulators.map((e) => withVersion(m, e.id, e.version)).join(", ")}`),
    status && el("small", { class: update ? "note good" : "note" }, status),
    have && el("button", {
      class: "btn danger", type: "button", disabled: busy,
      on: { click: () => { state.confirmUninstall = m.id; state.deleteData = false; setTab("overview"); render(); } },
    }, icon("trash"), "Uninstall"));
}

function uninstallPanel(m) {
  if (state.confirmUninstall !== m.id || !state.installed.has(m.id)) return null;
  const names = m.retrobat.emulators.map((e) => e.name).join(" and ");
  const dataDirs = m.retrobat.emulators.filter((e) => e.dataDir).map((e) => `${e.emulatorDir}/${e.dataDir}`.replaceAll("/", "\\"));
  const ownFiles = m.retrobat.emulators.filter((e) => e.dataFiles?.length).map((e) => e.emulatorDir.replaceAll("/", "\\"));
  const box = el("input", { type: "checkbox", checked: state.deleteData, on: { change: () => (state.deleteData = box.checked) } });
  return el("div", { class: "panel job failed" },
    el("h3", {}, `Uninstall ${m.name}?`),
    el("p", {}, isApp(m) ? `Removes ${names} from RetroBat and its ${m.retrobat.systemName} system.`
      : builtin(m)
      ? `Removes ${names} from RetroBat. RetroBat's ${m.retrobat.systemId} system and its own files stay, and so do your games and the bios folder.`
      : extend(m)
      ? `Removes ${names} from RetroBat's ${systemLabel(m)} system. RetroBat's own emulators stay, and so do your games, the bios folder and ${names}'s memory cards in saves\\${m.retrobat.systemId}.`
      : `Removes ${names} and ${theSystems(m)} from RetroBat. Your games in ${romsFolders(m)} and the bios folder stay.`),
    dataDirs.length > 0 && el("label", { class: "check" }, box,
      el("span", {}, isApp(m) ? `Also delete its data and settings in ${dataDirs.join(", ")}` : `Also delete saves, settings and the keys copied into ${dataDirs.join(", ")}`)),
    ownFiles.length > 0 && el("label", { class: "check" }, box, el("span", {}, `Also delete its settings in ${ownFiles.join(", ")}`)),
    el("div", { class: "row" },
      el("button", { class: "btn danger", type: "button", on: { click: () => startUninstall(m, box.checked) } }, icon("trash"), "Uninstall"),
      el("button", { class: "btn", type: "button", on: { click: () => { state.confirmUninstall = null; render(); } } }, "Cancel")));
}

function overviewTab(m) {
  return [
    recordPanel(),
    uninstallPanel(m),
    jobPanel(m),
    winfspPanel(m),
    shotsPanel(m),
    el("div", { class: "panel" },
      el("h3", {}, "About"),
      el("p", {}, m.description || "No description yet."),
      el("p", { class: "note" }, builtin(m)
        ? `Fills RetroBat's own “${m.retrobat.systemId}” system: RetroBat runs the emulators, RUA only gets them.`
        : extend(m)
        ? `Adds ${m.name} to the emulators of RetroBat's own ${systemLabel(m)} system. To use it, open the system's or a game's advanced options in RetroBat and pick it under Emulator.`
        : systemsOf(m).length > 1
        ? `Adds ${systemsOf(m).length} systems to EmulationStation, each in its own es_systems_<system>.cfg. A system your RetroBat already has stays as it is.`
        : isApp(m) ? `Goes in RetroBat's ${m.retrobat.systemName} system, which RUA adds with the first media app you install and removes with the last.`
        : `Adds a “${m.retrobat.systemId}” system to EmulationStation in its own es_systems_${m.retrobat.systemId}.cfg.`)),
    m.warnings.length > 0 && el("div", { class: "panel" },
      el("h3", {}, "Before you install"),
      el("ul", { class: "warn-list" }, m.warnings.map((w) => el("li", {}, icon("alert"), el("span", {}, w))))),
    biosPanel(m),
    emulatorsPanel(m),
  ];
}

// Where the player puts keys, firmware and such: each bios folder an
// emulator takes files from, with the files it takes.
// Bios panels on screen, checked again when RUA gets the focus back (after
// the player has put files in the folder in Explorer)
// The WinFsp panel looks again then too.
const biosRefreshers = new Set();
const lookAgain = () => {
  for (const refresh of [...biosRefreshers]) refresh();
};
window.addEventListener("focus", lookAgain);

// By the main button, when keys or firmware a game needs aren't there: goes to
// the panel about them
function keysHint(m, setTab) {
  if (!m.retrobat.emulators.some((e) => e.biosFiles?.length)) return null;
  const hint = el("button", { class: "keys-hint", type: "button", hidden: true, on: { click: () => {
    setTab("overview");
    document.getElementById("keys")?.scrollIntoView({ block: "center" });
  } } });
  const args = { retrobatRoot: state.retrobatRoot, manifestJson: JSON.stringify(m) };
  let shown = false;
  const refresh = async () => {
    if (shown && !hint.isConnected) {
      biosRefreshers.delete(refresh);
      return;
    }
    const s = await call("bios_status", args).catch(() => null);
    shown = true;
    const missing = s && !s.ready ? s.items.filter((i) => i.required && !i.found) : [];
    hint.hidden = !missing.length;
    hint.replaceChildren(icon("key"), `Missing: ${missing.map(biosItemName).join(" and ")}`);
  };
  biosRefreshers.add(refresh);
  refresh();
  return hint;
}

// Open Arcade Loader needs WinFsp for games in .squashfs files: said here
// only when this PC doesn't have it
function winfspPanel(m) {
  if (!m.retrobat.romExtensions.some((e) => e.toLowerCase() === ".squashfs")) return null;
  const note = el("p", { class: "note bad", hidden: true });
  const panel = el("div", { class: "panel", hidden: true },
    el("h3", {}, "This PC needs WinFsp"),
    el("p", {}, `${m.name} plays games in .squashfs files with WinFsp, a free Windows program that isn't on this PC. Games in folders work without it.`),
    note,
    el("button", { class: "btn", type: "button", on: { click: async () => {
      try {
        await call("open_winfsp_page");
      } catch (e) {
        note.textContent = errorText(e);
        note.hidden = false;
      }
    } } }, icon("download"), "Get WinFsp from winfsp.dev"));
  let shown = false;
  const refresh = async () => {
    if (shown && !panel.isConnected) {
      biosRefreshers.delete(refresh);
      return;
    }
    panel.hidden = !(await call("needs_winfsp", { manifestJson: JSON.stringify(m) }).catch(() => false));
    shown = true;
  };
  biosRefreshers.add(refresh);
  refresh();
  return panel;
}

function biosPanel(m) {
  const folders = new Map();
  for (const e of m.retrobat.emulators) {
    for (const b of e.biosFiles || []) {
      const files = folders.get(b.from) || new Set();
      b.files.forEach((f) => files.add(f));
      folders.set(b.from, files);
    }
  }
  if (folders.size === 0) return null;
  const names = m.retrobat.emulators.map((e) => e.name);
  const who = names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0];
  const installed = state.retrobatOk && state.installed.has(m.id);
  const intro = el("p", {}, builtin(m)
    ? `Put your own files in RetroBat's bios folder. RUA copies them into ${who} when it installs them; after you add or change them, copy them again here.`
    : `Put your own files in RetroBat's bios folder. RUA gives them to ${who} before every game, so they live in one place.`);
  if (!state.retrobatOk) {
    return el("div", { class: "panel" }, el("h3", {}, "Keys and firmware"), intro,
      el("dl", { class: "facts" }, [...folders].map(([dir, files]) =>
        el("div", {}, el("dt", {}, dir.replaceAll("/", "\\")), el("dd", {}, [...files].join(", "))))));
  }

  const body = el("div", {}, el("p", { class: "note" }, "Looking in the bios folder…"));
  const panel = el("div", { class: "panel", id: "keys" }, el("h3", {}, "Keys and firmware"), intro, body);
  const args = { retrobatRoot: state.retrobatRoot, manifestJson: JSON.stringify(m) };
  let busy = false;
  const refresh = async () => {
    if (!panel.isConnected && panel.dataset.shown) {
      biosRefreshers.delete(refresh);
      return;
    }
    if (busy) return;
    busy = true;
    try {
      const s = await call("bios_status", args);
      panel.dataset.shown = "1";
      body.replaceChildren(...biosStatusView(m, s, installed, args, refresh));
    } catch (e) {
      body.replaceChildren(el("p", { class: "note bad" }, errorText(e)));
    } finally {
      busy = false;
    }
  };
  biosRefreshers.add(refresh);
  refresh();
  return panel;
}

// "prod.keys", or the folder for a pattern: "firmware"
function biosItemName(i) {
  const parts = i.label.split("\\");
  return parts.at(-1).includes("*") ? parts.at(-2) : parts.at(-1);
}

function biosStatusView(m, s, installed, args, refresh) {
  const missing = s.items.filter((i) => i.required && !i.found);
  const summary = s.ready
    ? el("p", { class: "note good" }, installed && s.pending === 0
      ? "Everything needed is there, and the emulators have it."
      : "Everything needed is there.")
    : el("p", { class: "note bad" }, `Missing: ${missing.map(biosItemName).join(" and ")}. Games won't start without ${missing.length > 1 ? "them" : "it"}.`);
  const list = el("ul", { class: "bios-list" }, s.items.map((i) => {
    const state_ = i.found ? "found" : i.required ? "missing" : "optional";
    const what = i.found
      ? (i.label.includes("*") ? `${i.count} file${i.count === 1 ? "" : "s"}` : "Found")
      : i.required ? "Missing" : "Optional, not there";
    return el("li", { class: state_ },
      icon(i.found ? "check" : i.required ? "cross" : "dot"),
      el("code", {}, i.label),
      el("span", {}, what));
  }));
  // Switch 2's emulators get the files before every game, so only RetroBat's
  // own systems can be behind
  const pending = installed && builtin(m) && s.pending > 0 && el("p", { class: "note" },
    "The emulators don't have your newest files yet: copy them.");
  const buttons = el("div", { class: "row" },
    s.folders.map((f) => el("button", { class: "btn", type: "button", on: { click: async (ev) => {
      // currentTarget is gone after the await
      const button = ev.currentTarget;
      try {
        await call("open_bios_folder", { ...args, folder: f });
      } catch (e) {
        button.textContent = errorText(e);
      }
    } } }, icon("folder"), `Open ${f.replaceAll("/", "\\")}`)),
    installed && el("button", { class: `btn${builtin(m) && s.pending > 0 ? " primary" : ""}`, type: "button",
      on: { click: (ev) => syncBios(m, ev.currentTarget, refresh) } },
      icon("download"), "Copy keys and firmware"),
    el("button", { class: "btn ghost", type: "button", on: { click: lookAgain } }, "Check again"));
  return [summary, list, pending, buttons].filter(Boolean);
}

function sourceText(src) {
  if (src.type === "github-tag") return `${src.downloadHosts[0]}, newest version on ${src.repo}'s GitHub`;
  if (src.type === "forgejo-release") return `${src.host}, newest release`;
  if (src.type !== "github-release") return src.type.replace("-", " ");
  return `${src.repo} on GitHub, newest ${src.prerelease ? "build" : "release"}`;
}

function emulatorsPanel(m) {
  const sys = m.retrobat.systemId;
  const many = m.retrobat.emulators.length > 1;
  return el("div", { class: "panel" },
    el("h3", {}, many ? `${m.retrobat.emulators.length} emulators` : isApp(m) ? "The app" : "Emulator"),
    many && el("p", { class: "note" }, builtin(m)
      ? "Pick which one runs games in EmulationStation, for the whole system or for one game."
      : `${m.retrobat.emulators[0].name} runs games unless you pick another in EmulationStation, for the whole system or for one game.`),
    el("div", { class: "emu-list" }, m.retrobat.emulators.map((e, i) =>
      el("div", { class: "emu" },
        el("div", { class: "emu-head" },
          el("strong", {}, e.name),
          i === 0 && many && !builtin(m) && el("span", { class: "tag" }, "Default"),
          el("span", { class: "emu-ver" }, /^\d/.test(e.version) ? `v${e.version}` : cap(e.version))),
        el("dl", { class: "facts" }, [
          ["Folder", e.emulatorDir],
          ["Program", e.executable],
          [isApp(m) ? "Data & settings" : "Saves & settings", e.dataDir ? `${e.emulatorDir}/${e.dataDir}` : builtin(m) ? "Where RetroBat keeps them"
            : extend(m) ? `saves/${m.retrobat.systemId}/${e.id} and ${e.emulatorDir}` : "The emulator's own"],
          ["Download", sourceText(e.source)],
          !isApp(m) && ["Options in RetroBat", builtin(m) ? "RetroBat's own"
            : e.settings?.length ? `${e.settings.length}, per system or per game` : "None"],
        ].filter(Boolean).map(([k, v]) => el("div", {}, el("dt", {}, k), el("dd", {}, v))))))));
}

function planTab(m) {
  if (!state.retrobatOk) {
    return [emptyState("folder", "Connect your RetroBat first",
      "The install plan lists the exact folders and files RUA would create in it.",
      el("button", { class: "btn primary", type: "button", on: { click: () => go({ page: "settings" }) } }, "Set folder"))];
  }
  const box = el("div", { class: "panel" }, el("p", { class: "note" }, "Working out the plan…"));
  // Paths from the RetroBat folder on, as the rest of RUA shows them
  const root = `${state.retrobatRoot.replaceAll("/", "\\").replace(/\\+$/, "")}\\`;
  const short = (path) => {
    const p = path.replaceAll("/", "\\");
    return p.toLowerCase().startsWith(root.toLowerCase()) ? p.slice(root.length) : p;
  };
  call("preview_install_plan", { retrobatRoot: state.retrobatRoot, manifestJson: JSON.stringify(m) })
    .then((p) => {
      box.replaceChildren(...[
        el("h3", {}, "What installing would do"),
        el("p", { class: "note" }, "A dry run: nothing has been changed. All of it goes in your RetroBat folder."),
        el("h3", { style: { marginTop: "16px" } }, "Folders"),
        el("ul", { class: "plan-list" }, p.directoriesToCreate.map((d) => el("li", { class: "mono" }, short(d)))),
        el("h3", {}, "Files"),
        el("ul", { class: "plan-list" }, p.filesToWrite.map((f) =>
          el("li", {}, el("span", { class: "mono" }, short(f.path)), el("small", {}, f.purpose)))),
        p.backupRequired && el("p", {}, "The copy you have now is kept in user\\rua\\backups until the next update."),
        p.warnings.length > 0 && el("ul", { class: "warn-list" }, p.warnings.map((w) => el("li", {}, icon("alert"), el("span", {}, w)))),
      ].filter(Boolean));
    })
    .catch((e) => box.replaceChildren(el("p", { class: "bad" }, errorText(e))));
  return [box];
}

function sidecarTab(m) {
  if (builtin(m)) {
    return [el("div", { class: "panel" },
      el("h3", {}, "EmulationStation system entry"),
      el("p", {}, `None: ${m.name} fills RetroBat's own “${m.retrobat.systemId}” system, so RUA adds nothing to EmulationStation.`))];
  }
  const pre = el("pre", { class: "code" }, "…");
  call("preview_system_cfg", { manifestJson: JSON.stringify(m), retrobatRoot: state.retrobatRoot || null })
    .then((xml) => (pre.textContent = xml))
    .catch((e) => (pre.textContent = errorText(e)));
  return [el("div", { class: "panel" },
    el("h3", {}, "EmulationStation system entry"),
    el("p", { class: "note" }, `RUA writes ${systemsOf(m).length > 1 ? "each of these as es_systems_<system>.cfg" : `this as es_systems_${m.retrobat.systemId}.cfg`}, next to RetroBat's own es_systems.cfg, which is never edited.`),
    extend(m) && el("p", { class: "note" }, "It holds RetroBat's own list of emulators for the system, with this one added at the end."),
    pre)].filter(Boolean);
}

function libraryPage() {
  const head = [el("h1", { class: "page-title" }, "Library"), el("p", { class: "page-sub" }, "Add-ons installed with RUA.")];
  if (state.recordError) return [...head, recordPanel()];
  if (state.installed.size === 0) {
    return [...head, emptyState("library", "Nothing installed yet",
      state.retrobatOk ? "Install an add-on from the catalog and it shows up here." : "Connect your RetroBat in Settings first.",
      el("button", { class: "btn primary", type: "button", on: { click: () => go({ page: "catalog" }) } }, "Browse the catalog"))];
  }
  return [...head, el("div", { class: "lib-list" }, [...state.installed.values()].map((a) => {
    const m = a.manifest;
    return el("button", { class: "panel lib-item", type: "button", title: m.name, on: { click: () => openAddon(m) } },
      thumb(m),
      el("div", { class: "lib-text" },
        el("strong", {}, m.name),
        el("small", { class: "note" }, a.emulators.map((e) => withVersion(m, e.id, e.version)).join(" · ")),
        el("small", { class: "note" }, `Installed ${new Date(a.installedAt * 1000).toLocaleDateString()}`)),
      hasUpdate(m.id) && el("span", { class: "badge update" }, icon("download"), "Update"));
  }))];
}

const emulatorName = (m, id) => m.retrobat.emulators.find((e) => e.id === id)?.name || id;

// Some versions start with the emulator's name ("KytyPS5-2026-12-04"): said once
function shortVersion(m, id, version) {
  const name = emulatorName(m, id);
  const rest = version?.toLowerCase().startsWith(name.toLowerCase()) ? version.slice(name.length).replace(/^[-_ ]+/, "") : "";
  return rest || version;
}
const withVersion = (m, id, version) => `${emulatorName(m, id)} ${shortVersion(m, id, version)}`;

// What an update check said, in one line
function updateLine(m) {
  const u = state.updates.get(m.id);
  if (!inCatalog(m.id)) return "No longer in RUA's catalog";
  if (!u || u === "checking") return "Checking…";
  if (u.error) return `Couldn't check: ${u.error}`;
  if (u.settingsOnly) return "New settings, without a download";
  const line = u.emulators.map((e) => {
    const name = emulatorName(m, e.id);
    if (e.error) return `${name}: couldn't check`;
    return e.latest && e.latest !== e.installed ? `${name} ${e.installed ? shortVersion(m, e.id, e.installed) : "not installed"} → ${shortVersion(m, e.id, e.latest)}` : withVersion(m, e.id, e.installed);
  }).join(" · ");
  return u.updateAvailable && !u.emulators.some((e) => e.latest && e.latest !== e.installed) ? `${line} · its setup has changed` : line;
}

function updatesPage() {
  const head = [el("h1", { class: "page-title" }, "Updates"), el("p", { class: "page-sub" }, "New versions of the add-ons you installed.")];
  if (state.recordError) return [...head, recordPanel()];
  if (state.installed.size === 0) return [...head, emptyState("download", "Nothing to update", "Nothing installed with RUA yet.")];
  const addons = [...state.installed.keys()].map(findAddon);
  addons.forEach((m) => checkUpdates(m));
  const busy = working();
  const waiting = updatable();
  const row = (m) => {
    const failed = state.updateErrors.get(m.id);
    const mine = state.job && !state.job.done && state.job.id === m.id;
    return el("div", { class: "panel lib-item" },
      thumb(m),
      el("div", { class: "lib-text" },
        el("strong", {}, m.name),
        el("small", { class: "note" }, updateLine(m)),
        failed && !mine && el("small", { class: "bad" }, `Update failed: ${failed}`)),
      el("div", { class: "row" },
        el("button", { class: "btn ghost", type: "button", title: `Details of ${m.name}`, on: { click: () => openAddon(m) } }, "Details"),
        hasUpdate(m.id) && inCatalog(m.id) && el("button", {
          class: "btn", type: "button", disabled: busy, title: `Update ${m.name}`, on: { click: () => startInstall(m) },
        }, icon("download"), mine ? "Updating…" : state.queue?.left.includes(m.id) ? "Waiting…" : "Update")));
  };
  const group = (m) => {
    const u = state.updates.get(m.id);
    if (hasUpdate(m.id) && inCatalog(m.id)) return "Ready to update";
    if (!inCatalog(m.id) || u?.error || u?.emulators?.some((e) => e.error)) return "Couldn't be checked";
    return !u || u === "checking" ? "Checking" : "Up to date";
  };
  const sections = ["Ready to update", "Checking", "Up to date", "Couldn't be checked"].map((title) => {
    const list = addons.filter((m) => group(m) === title);
    return list.length > 0 && [sectionHead(title), el("div", { class: "lib-list" }, list.map(row))];
  });
  // One started here stays to say how it went; from elsewhere, only while it runs
  const running = state.job?.kind === "install" && (!state.job.done || state.job.from === "updates") && addons.find((m) => m.id === state.job.id);
  return [...head,
    el("div", { class: "page-actions" },
      waiting.length > 0 && el("button", { class: "btn primary", type: "button", disabled: busy, on: { click: updateAll } },
        icon("download"), state.queue ? "Updating…" : waiting.length > 1 ? `Update all (${waiting.length})` : "Update all"),
      el("button", { class: "btn", type: "button", disabled: busy, on: { click: () => checkAllUpdates({ force: true }) } }, "Check again")),
    running && jobPanel(running),
    sections];
}

function settingsPage() {
  const input = el("input", { type: "text", value: state.retrobatRoot, placeholder: "C:\\RetroBat", spellcheck: false });
  const note = el("p", { class: "note", style: { margin: "10px 0 0" } });
  const save = async () => {
    state.retrobatRoot = input.value.trim();
    localStorage.setItem("rua.retrobatRoot", state.retrobatRoot);
    await checkRetroBat();
    await loadInstalled();
    loadCatalog();
    note.className = state.retrobatOk ? "note" : "bad";
    note.style.margin = "10px 0 0";
    note.textContent = !state.retrobatRoot ? "Cleared."
      : state.retrobatOk ? "Found RetroBat." : "No RetroBat here: the folder needs retrobat.exe and an emulationstation folder.";
  };
  input.addEventListener("keydown", (e) => e.key === "Enter" && save());

  // Windows folder picker (Tauri dialog plugin); picking a folder checks it right away
  const browse = async () => {
    const dialog = window.__TAURI__?.dialog;
    if (!dialog) {
      note.className = "bad";
      note.textContent = "The folder picker only works in the RUA app.";
      return;
    }
    try {
      const picked = await dialog.open({
        directory: true,
        multiple: false,
        title: "Choose your RetroBat folder",
        defaultPath: input.value.trim() || undefined,
      });
      if (typeof picked === "string" && picked) {
        input.value = picked;
        await save();
      }
    } catch (e) {
      note.className = "bad";
      note.textContent = errorText(e);
    }
  };

  return [
    el("h1", { class: "page-title" }, "Settings"),
    el("p", { class: "page-sub" }, "Where RetroBat lives."),
    el("div", { class: "panel", style: { maxWidth: "720px" } },
      el("div", { class: "field" },
        el("label", {}, "RetroBat folder"),
        el("div", { class: "inline" },
          input,
          el("button", { class: "btn", type: "button", on: { click: browse } }, icon("folder"), "Browse…"),
          el("button", { class: "btn primary", type: "button", on: { click: save } }, "Check"))),
      note),
    aboutPanel(),
  ];
}

function aboutPanel() {
  const u = state.appUpdate;
  const c = state.catalogInfo;
  const updateLine = !u || u === "checking" ? "Checking for a newer RUA…"
    : u.error ? `Couldn't check for a newer RUA: ${u.error}`
    : u.available ? `RUA ${u.latest} is out.` : "This is the newest RUA.";
  const catalogLine = !c ? "Loading the catalog…"
    : `Catalog ${c.sequence ?? "?"} (${{ online: "just fetched", saved: "fetched earlier", "built-in": "built into RUA" }[c.source] || c.source})`
      + (c.error ? `. Couldn't get the online one: ${c.error}` : "");
  return el("div", { class: "panel", id: "about", style: { maxWidth: "720px" } },
    el("h3", {}, `RUA ${state.version}`),
    el("p", {}, updateLine),
    el("p", { class: "note" }, catalogLine),
    el("p", { class: "note" }, "The catalog and RUA's own updates are only used when they're signed with RUA's key."),
    el("div", { class: "row" },
      el("button", { class: "btn", type: "button", on: { click: () => { checkAppUpdate(); loadCatalog(); } } }, icon("download"), "Check now"),
      u?.available && u.canApply && el("button", { class: "btn primary", type: "button", on: { click: updateApp } }, "Update RUA")));
}

// ---------------------------------------------------------------- shell

const NAV = [
  ["home", "Home", "home"],
  ["catalog", "Catalog", "search"],
  ["library", "Library", "library"],
  ["updates", "Updates", "download"],
];

function drawNav() {
  const current = ["addon", "center"].includes(state.route.page) ? (state.history.at(-1)?.page || "home") : state.route.page;
  document.getElementById("nav").replaceChildren(...NAV.map(([page, label, ic]) =>
    el("button", {
      class: "nav-item" + (current === page ? " active" : ""),
      type: "button",
      on: { click: () => { state.history = []; go({ page }, { remember: false }); } },
    }, icon(ic), label, page === "updates" && updatable().length > 0 && el("span", { class: "count" }, updatable().length))));
  const settings = document.getElementById("settings-link");
  settings.classList.toggle("active", current === "settings");
}

function render() {
  const r = state.route;
  const key = r.page === "addon" ? `addon:${r.id}` : r.page;
  const focused = rememberFocus();
  drawNav();
  // Settings redraws only what changes by itself, so a folder being typed and
  // the answer about it stay
  const about = document.getElementById("about");
  if (key === "settings" && lastPageKey === key && about) {
    about.replaceWith(aboutPanel());
    restoreFocus(focused, true);
    return;
  }
  const page = {
    home: homePage,
    catalog: catalogPage,
    library: libraryPage,
    updates: updatesPage,
    settings: settingsPage,
    center: centerPage,
    addon: () => addonPage(r),
  }[r.page] || homePage;
  mainEl.replaceChildren(...page().flat(Infinity).filter(Boolean));
  paintBackdrop(r);
  // fade a page in when it's a new page, not on every redraw of the same one
  restoreFocus(focused, key === lastPageKey);
  if (key !== lastPageKey) {
    lastPageKey = key;
    mainEl.classList.remove("enter");
    void mainEl.offsetWidth;
    mainEl.classList.add("enter");
  }
}

let lastPageKey = null;

// The window's glows: orange, violet and teal, or an add-on's own colours on
// its page.
function paintBackdrop(r) {
  const m = r.page === "addon" ? findAddon(r.id) : r.page === "center" ? CENTER : null;
  const tint = m && SYSTEM_ART[artId(m)]?.tint;
  const root = document.documentElement.style;
  root.setProperty("--glow-a", tint ? tint[0] : "#ff8a2b");
  root.setProperty("--glow-b", tint ? tint[1] : "#7c3aed");
  root.setProperty("--glow-c", tint ? tint[0] : "#14b8a6");
}

// ---------------------------------------------------------------- controller
// RUA can be opened from EmulationStation, so a pad works it too: d-pad or left
// stick to move, A to choose, B to go back, LB and RB for the pages, the right
// stick to scroll, Select + Start to close RUA. Only while RUA has the focus.

const usingPad = () => document.body.classList.contains("pad");
const sideEl = document.querySelector(".side");

function focusables(root = document) {
  return [...root.querySelectorAll("button:not([disabled]), input:not([disabled])")]
    .filter((n) => n.getClientRects().length > 0);
}

const focusName = (n) => `${n.tagName}|${n.title || n.placeholder || n.closest("label")?.textContent || n.textContent}`;

// A redraw replaces the buttons: the focus goes to the same one, or for a pad
// to the one in its place
function rememberFocus() {
  const n = document.activeElement;
  if (!n || n === document.body || !n.matches("button, input")) return null;
  const root = mainEl.contains(n) ? mainEl : sideEl;
  return { root, name: focusName(n), at: focusables(root).indexOf(n), rect: n.getBoundingClientRect() };
}

function restoreFocus(was, samePage) {
  if (was && (samePage || was.root === sideEl)) {
    if (document.activeElement !== document.body) return;
    const list = focusables(was.root);
    const same = list.filter((n) => focusName(n) === was.name);
    const next = same.find((n) => list.indexOf(n) === was.at) || same[0]
      || (usingPad() && list[Math.min(Math.max(was.at, 0), list.length - 1)]);
    next?.focus({ preventScroll: true });
  } else if (usingPad()) {
    firstChoice()?.focus({ preventScroll: true });
  }
}

const firstChoice = () => focusables(mainEl).find((n) => n.matches(".btn.primary, .poster, button.lib-item")) || focusables(mainEl)[0] || focusables(sideEl)[0];

function padMove(dir) {
  const from = document.activeElement;
  if (!from || from === document.body) {
    firstChoice()?.focus();
    return;
  }
  const r = from.getBoundingClientRect();
  const flat = dir === "left" || dir === "right";
  const inSide = sideEl.contains(from);
  const pick = (root, onScreen) => {
    let best = null;
    for (const n of focusables(root)) {
      if (n === from) continue;
      const c = n.getBoundingClientRect();
      if (onScreen && (c.bottom < 0 || c.top > innerHeight)) continue;
      const ahead = { left: r.left - c.right, right: c.left - r.right, up: r.top - c.bottom, down: c.top - r.bottom }[dir];
      if (ahead < -4) continue;
      const aside = flat ? Math.max(0, c.top - r.bottom, r.top - c.bottom) : Math.max(0, c.left - r.right, r.left - c.right);
      // Along a row, only what's in that row; the sidebar and page can be apart
      if (flat && aside > 0 && !onScreen) continue;
      const off = flat ? Math.abs(c.top + c.bottom - r.top - r.bottom) : Math.abs(c.left + c.right - r.left - r.right);
      const score = Math.max(0, ahead) + aside * 3 + off * 0.15;
      if (!best || score < best.score) best = { n, score };
    }
    return best?.n;
  };
  let to = pick(inSide ? sideEl : mainEl, false);
  if (!to && dir === "left" && !inSide) to = sideEl.querySelector(".nav-item.active");
  if (!to && dir === "right" && inSide) to = pick(mainEl, true);
  if (to) {
    to.focus({ preventScroll: true });
    to.scrollIntoView({ block: "nearest", inline: "nearest" });
  } else if (!flat && !inSide) {
    mainEl.scrollBy(0, dir === "down" ? 200 : -200);
  }
}

function padPage(step) {
  const pages = [...NAV.map(([page]) => page), "settings"];
  const current = ["addon", "center"].includes(state.route.page) ? (state.history.at(-1)?.page || "home") : state.route.page;
  const at = Math.max(0, pages.indexOf(current));
  state.history = [];
  go({ page: pages[(at + step + pages.length) % pages.length] }, { remember: false });
}

function padPress(what) {
  const box = document.querySelector("dialog[open]");
  if (box) {
    if (what === "left" || what === "right") box.dispatchEvent(new KeyboardEvent("keydown", { key: what === "left" ? "ArrowLeft" : "ArrowRight" }));
    else if (what === "ok" || what === "back") box.click();
  } else if (what === "ok") {
    if (document.activeElement && document.activeElement !== document.body) document.activeElement.click();
    else firstChoice()?.focus();
  } else if (what === "back") {
    if (state.confirmUninstall) {
      state.confirmUninstall = null;
      render();
    } else if (["addon", "center"].includes(state.route.page)) back();
    else if (state.route.page !== "home") go({ page: "home" }, { remember: false });
  } else if (what === "prev" || what === "next") padPage(what === "next" ? 1 : -1);
  else padMove(what);
}

const pad = { running: false, held: null, repeatAt: 0, quitting: false, last: 0 };

function readPads() {
  const now = { buttons: new Set(), scroll: 0, connected: false };
  for (const g of navigator.getGamepads()) {
    if (!g || g.mapping !== "standard") continue;
    now.connected = true;
    const down = (i) => g.buttons[i]?.pressed;
    const [x = 0, y = 0, , ry = 0] = g.axes;
    const [ok, no] = state.padSwapped ? [1, 0] : [0, 1];
    const wide = Math.abs(x) > Math.abs(y);
    for (const [name, on] of [
      ["ok", down(ok)], ["back", down(no)], ["prev", down(4)], ["next", down(5)], ["select", down(8)], ["start", down(9)],
      ["up", down(12) || (!wide && y < -0.6)], ["down", down(13) || (!wide && y > 0.6)],
      ["left", down(14) || (wide && x < -0.6)], ["right", down(15) || (wide && x > 0.6)],
    ]) if (on) now.buttons.add(name);
    if (Math.abs(ry) > 0.2) now.scroll = ry;
  }
  return now;
}

const busyNow = () => working() || (state.appJob && !state.appJob.error);

function padFrame(time) {
  const now = readPads();
  if (!now.connected) {
    pad.running = false;
    return;
  }
  requestAnimationFrame(padFrame);
  const elapsed = Math.min(50, time - pad.last);
  pad.last = time;
  // What's held when RUA gets the focus was meant for something else
  if (!document.hasFocus() || !pad.held) {
    pad.held = document.hasFocus() ? now.buttons : null;
    pad.quitting = false;
    return;
  }
  if (now.buttons.size || now.scroll) document.body.classList.add("pad");
  if (now.buttons.has("select") && now.buttons.has("start")) pad.quitting = true;
  else if (pad.quitting && !now.buttons.has("select") && !now.buttons.has("start")) {
    // On release, so EmulationStation doesn't get the buttons too
    pad.quitting = false;
    if (!busyNow()) call("quit_app").catch(() => {});
  }
  if (now.scroll) mainEl.scrollBy(0, now.scroll * elapsed * 1.2);
  for (const b of now.buttons) {
    if (b === "select" || b === "start") continue;
    const fresh = !pad.held.has(b);
    const repeats = ["up", "down", "left", "right"].includes(b);
    if (fresh || (repeats && time >= pad.repeatAt)) {
      pad.repeatAt = time + (fresh ? 400 : 110);
      padPress(b);
    }
  }
  pad.held = now.buttons;
}

function startPad() {
  if (pad.running) return;
  pad.running = true;
  pad.held = null;
  requestAnimationFrame(padFrame);
}
window.addEventListener("gamepadconnected", startPad);
window.addEventListener("mousemove", (e) => {
  if (e.movementX || e.movementY) document.body.classList.remove("pad");
});

// Sidebar footer buttons get their icons once
for (const b of document.querySelectorAll("[data-icon]")) b.prepend(icon(b.dataset.icon));
document.getElementById("settings-link").addEventListener("click", () => { state.history = []; go({ page: "settings" }, { remember: false }); });
document.getElementById("github-link").addEventListener("click", () => call("open_project_page").catch(() => {}));
document.getElementById("retrobat-chip").addEventListener("click", () => { state.history = []; go({ page: "settings" }, { remember: false }); });
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && ["addon", "center"].includes(state.route.page)) back();
});

(async () => {
  try {
    state.manifests = await call("list_bundled_manifests");
    state.version = await call("app_version").catch(() => "");
  } catch (e) {
    mainEl.replaceChildren(emptyState("alert", "Couldn't load the catalog", errorText(e)));
    return;
  }
  // RUA_RETROBAT at startup wins over the saved folder, and is saved
  try {
    const given = await call("startup_retrobat_root");
    if (given) {
      state.retrobatRoot = given;
      localStorage.setItem("rua.retrobatRoot", given);
    }
  } catch { /* older core: keep the saved folder */ }
  await checkRetroBat();
  await loadInstalled();
  render();
  // Then the online catalog and RUA's own updates, without holding up the page
  loadCatalog();
  checkAppUpdate();
})();
