// RUA UI. Pages: Home, Catalog, Library, Updates, Settings and one page per
// add-on. Data comes from the Rust core (commands.rs); nothing here writes to
// disk yet, installs are previewed only.
//
// Manifest text is only ever set with textContent, never as HTML. The only
// innerHTML is the fixed SVG icons below.

const invoke = window.__TAURI__?.core?.invoke;

// ---------------------------------------------------------------- icons

const ICONS = {
  home: '<path d="M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6h-6v6H4a1 1 0 0 1-1-1z"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
  library: '<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>',
  download: '<path d="M12 3v12m0 0 5-5m-5 5-5-5"/><path d="M4 19h16"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
  back: '<path d="m15 18-6-6 6-6"/>',
  plan: '<path d="M9 6h11M9 12h11M9 18h11"/><path d="m3 6 1 1 2-2M3 12l1 1 2-2M3 18l1 1 2-2"/>',
  code: '<path d="m8 8-4 4 4 4M16 8l4 4-4 4"/>',
  chip: '<rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/>',
  memory: '<rect x="3" y="7" width="18" height="10" rx="2"/><path d="M7 7v10M11 7v10M15 7v10"/>',
  key: '<circle cx="8" cy="15" r="4"/><path d="m11 12 9-9m-4 4 3 3"/>',
  disc: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2.5"/>',
  windows: '<path d="M3 5.5 10.5 4.5v7H3zM12 4.3 21 3v8.5h-9zM3 12.5h7.5v7L3 18.5zM12 12.5h9V21l-9-1.3z"/>',
  alert: '<path d="M12 3 2 20h20z"/><path d="M12 10v4M12 17h.01"/>',
  box: '<path d="m21 8-9-5-9 5 9 5z"/><path d="M3 8v8l9 5 9-5V8"/>',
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
const CATEGORY = { games: "Games", utilities: "Utilities", developer: "Developer" };

// ---------------------------------------------------------------- state

const state = {
  route: { page: "home" },
  history: [],
  manifests: [],
  retrobatRoot: localStorage.getItem("rua.retrobatRoot") || "",
  retrobatOk: false,
  catalog: { query: "", category: "all", sort: "az", hideExperimental: false, noBios: false },
  // id -> what RUA installed (user\rua\installed.json)
  installed: new Map(),
  // The install running now: { id, name, step, bytes, error, done }
  job: null,
};

// ---- installing ----

async function loadInstalled() {
  state.installed = new Map();
  if (!state.retrobatOk) return;
  try {
    const s = await call("installed_addons", { retrobatRoot: state.retrobatRoot });
    for (const a of s.addons) state.installed.set(a.manifest.id, a);
  } catch { /* nothing installed */ }
}

window.__TAURI__?.event?.listen("rua-install", ({ payload: p }) => {
  if (!state.job) return;
  if (p.kind === "step") {
    state.job.step = p.detail;
    if (p.step !== "downloading") state.job.bytes = null;
  } else if (p.kind === "bytes") {
    state.job.bytes = p;
  }
  drawJob();
});

async function startInstall(m) {
  if (state.job && !state.job.done) return;
  state.job = { id: m.id, name: m.name, step: "Starting…", bytes: null, error: null, done: false };
  render();
  try {
    await call("install_addon", { retrobatRoot: state.retrobatRoot, manifestJson: JSON.stringify(m) });
    state.job.done = true;
    state.job.step = `${m.name} is installed. Restart RetroBat to see the ${m.retrobat.systemId} system.`;
  } catch (e) {
    state.job.done = true;
    state.job.error = errorText(e);
  }
  await loadInstalled();
  render();
}

const mb = (n) => `${(n / 1048576).toFixed(n < 10 * 1048576 ? 1 : 0)} MB`;

// The install panel, drawn in place so progress doesn't redraw the page
let jobEl = null;
function jobPanel(m) {
  if (!state.job || state.job.id !== m.id) return null;
  jobEl = el("div", { class: "panel job" });
  drawJob();
  return jobEl;
}

function drawJob() {
  const j = state.job;
  if (!jobEl || !j) return;
  const b = j.bytes;
  const pct = b && b.total ? Math.min(100, Math.round((b.done / b.total) * 100)) : null;
  jobEl.className = "panel job" + (j.error ? " failed" : j.done ? " ok" : "");
  jobEl.replaceChildren(...[
    el("h3", {}, j.error ? "Install failed" : j.done ? "Installed" : `Installing ${j.name}`),
    el("p", { class: j.error ? "bad" : "" }, j.error || j.step),
    !j.done && b && el("div", { class: "bar" }, el("span", { style: { width: `${pct ?? 0}%` } })),
    !j.done && b && el("p", { class: "note" }, b.total ? `${mb(b.done)} of ${mb(b.total)} · ${pct}%` : mb(b.done)),
  ].filter(Boolean));
}

const mainEl = document.getElementById("main");

function go(route, { remember = true } = {}) {
  if (remember) state.history.push(state.route);
  state.route = route;
  render();
  mainEl.scrollTop = 0;
}

function back() {
  state.route = state.history.pop() || { page: "home" };
  render();
}

// ---------------------------------------------------------------- generated art
// Add-ons have no cover art yet: each gets a colour from its id, its system
// name as a big watermark, and its name on the poster.

function hue(id) {
  let h = 0;
  for (const ch of id) h = (h * 31 + ch.charCodeAt(0)) % 360;
  return h;
}

function art(m, { name = true, backdrop = false } = {}) {
  const h = hue(m.id);
  return el("div", {
    class: backdrop ? "art backdrop" : "art",
    style: {
      background: `linear-gradient(155deg, hsl(${h} 70% 38%), hsl(${(h + 45) % 360} 75% 16%) 70%, hsl(${(h + 70) % 360} 60% 9%))`,
    },
  },
    el("div", {
      class: "art-system",
      // fit the system name on one line of a poster (about 140px wide)
      style: backdrop ? null : { fontSize: `${Math.min(46, Math.floor(220 / Math.max(m.retrobat.systemId.length, 1)))}px` },
    }, m.retrobat.systemId),
    name && el("div", { class: "art-name" }, m.name));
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
}

// ---------------------------------------------------------------- pieces

function posterCard(m) {
  const flag = m.status !== "stable" ? el("span", { class: `flag ${m.status}` }, cap(m.status)) : null;
  const cover = art(m);
  cover.classList.add("cover");
  if (flag) cover.append(flag);
  return el("button", {
    class: "poster",
    type: "button",
    title: m.name,
    on: { click: () => go({ page: "addon", id: m.id, tab: "overview" }) },
  },
    cover,
    el("span", { class: "p-name" }, m.name),
    el("span", { class: "p-sub" }, `${cap(m.subcategory)} · v${m.version}`));
}

function needsTags(m) {
  const r = m.requirements || {};
  return [
    el("span", { class: `tag status-${m.status}` }, cap(m.status)),
    r.os === "windows-x64" && el("span", { class: "tag" }, icon("windows"), "Windows x64"),
    r.minRamGb && el("span", { class: "tag" }, icon("memory"), `${r.minRamGb} GB RAM`),
    r.minVramGb && el("span", { class: "tag" }, icon("chip"), `${r.minVramGb} GB VRAM`),
    m.retrobat.requiresBios && el("span", { class: "tag" }, icon("key"), "Your own BIOS / keys"),
    el("span", { class: "tag" }, icon("disc"), m.retrobat.romExtensions.join(" ")),
  ];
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

function homePage() {
  const featured = state.manifests[0];
  const out = [];

  if (featured) {
    const poster = art(featured);
    poster.classList.add("hero-poster");
    out.push(el("section", { class: "hero" },
      art(featured, { name: false, backdrop: true }),
      el("div", { class: "hero-body" },
        el("span", { class: "eyebrow" }, el("span", { class: "pulse" }),
          `Featured · ${CATEGORY[featured.category]} · ${featured.retrobat.systemId}`),
        el("h1", { class: "hero-title" }, featured.name),
        el("p", { class: "hero-desc" }, featured.description || featured.warnings[0] || ""),
        el("div", { class: "hero-actions" },
          el("button", {
            class: "btn primary big", type: "button",
            on: { click: () => go({ page: "addon", id: featured.id, tab: "plan" }) },
          }, icon("plan"), "Preview install"),
          el("button", {
            class: "btn big", type: "button",
            on: { click: () => go({ page: "addon", id: featured.id, tab: "overview" }) },
          }, "Details"))),
      poster));
  }

  if (!state.retrobatOk) {
    out.push(el("div", { class: "panel", style: { marginTop: "18px", display: "flex", alignItems: "center", gap: "16px" } },
      icon("folder"),
      el("div", { style: { flex: "1" } },
        el("h3", { style: { margin: "0 0 2px" } }, "Connect your RetroBat"),
        el("span", { class: "note" }, "RUA installs next to RetroBat, never inside its system folder. Point it at your RetroBat folder to preview installs.")),
      el("button", { class: "btn primary", type: "button", on: { click: () => go({ page: "settings" }) } }, "Set folder")));
  }

  for (const [key, title] of Object.entries(CATEGORY)) {
    const list = state.manifests.filter((m) => m.category === key);
    if (!list.length) continue;
    out.push(
      sectionHead(title, () => { state.catalog.category = key; go({ page: "catalog" }); }),
      el("div", { class: "row" }, list.map(posterCard)));
  }

  if (!state.manifests.length) out.push(emptyState("box", "No add-ons yet", "The catalog is empty."));
  return out;
}

function catalogPage() {
  const c = state.catalog;
  const grid = el("div", { class: "grid" });
  const count = el("div", { class: "result-count" });

  const refresh = () => {
    const q = c.query.trim().toLowerCase();
    let list = state.manifests.filter((m) =>
      (c.category === "all" || m.category === c.category) &&
      (!c.hideExperimental || m.status !== "experimental") &&
      (!c.noBios || !m.retrobat.requiresBios) &&
      (!q || [m.name, m.id, m.subcategory, m.retrobat.systemId, m.description || ""].some((s) => s.toLowerCase().includes(q))));
    const order = { stable: 0, beta: 1, experimental: 2, deprecated: 3 };
    list.sort(c.sort === "status"
      ? (a, b) => order[a.status] - order[b.status] || a.name.localeCompare(b.name)
      : (a, b) => a.name.localeCompare(b.name));
    count.textContent = `${list.length} add-on${list.length === 1 ? "" : "s"}`;
    grid.replaceChildren(...(list.length ? list.map(posterCard)
      : [emptyState("search", "Nothing matches", "Try another search or filter.")]));
    if (!list.length) grid.style.display = "block"; else grid.style.display = "";
  };

  const seg = (options, get, set) => {
    const wrap = el("div", { class: "seg" });
    const draw = () => wrap.replaceChildren(...options.map(([value, label]) =>
      el("button", {
        type: "button", class: get() === value ? "on" : "",
        on: { click: () => { set(value); draw(); refresh(); } },
      }, label)));
    draw();
    return wrap;
  };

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
    el("label", { class: "search" }, icon("search"), search),
    el("div", { class: "filters" },
      el("span", { class: "label" }, "SHOW"),
      seg([["all", "All"], ["games", "Games"], ["utilities", "Utilities"], ["developer", "Developer"]],
        () => c.category, (v) => (c.category = v)),
      seg([["az", "A to Z"], ["status", "Most stable"]], () => c.sort, (v) => (c.sort = v)),
      el("span", { class: "label" }, "ONLY"),
      el("div", { style: { display: "flex", gap: "22px", flexWrap: "wrap" } },
        toggle("Hide experimental", "hideExperimental"),
        toggle("No BIOS needed", "noBios")),
      el("span")),
    count,
    grid,
  ];
  refresh();
  setTimeout(() => search.focus(), 0);
  return out;
}

function addonPage(route) {
  const m = state.manifests.find((x) => x.id === route.id);
  if (!m) return [emptyState("box", "Add-on not found", "It may have been removed from the catalog.")];

  const poster = art(m);
  poster.classList.add("hero-poster");
  const setTab = (tab) => go({ ...route, tab }, { remember: false });

  const hero = el("section", { class: "detail-hero" },
    art(m, { name: false, backdrop: true }),
    el("button", { class: "btn back", type: "button", on: { click: back } }, icon("back"), "Back"),
    el("div", { class: "detail-head" },
      poster,
      el("div", { class: "detail-info" },
        el("span", { class: "eyebrow" }, el("span", { class: "pulse" }),
          `${CATEGORY[m.category]} · ${m.retrobat.systemId}`),
        el("h1", { class: "detail-title" }, m.name),
        el("p", { class: "meta" }, `${cap(m.subcategory)} · v${m.version}`),
        el("div", { class: "tags" }, needsTags(m))),
      el("div", { class: "detail-cta" }, installButton(m, setTab))));

  const tabs = el("div", { class: "tabs" },
    [["overview", "Overview"], ["plan", "Install plan"], ["sidecar", "System entry"]].map(([key, label]) =>
      el("button", { type: "button", class: route.tab === key ? "on" : "", on: { click: () => setTab(key) } }, label)));

  const left = el("div");
  if (route.tab === "plan") left.append(...planTab(m).filter(Boolean));
  else if (route.tab === "sidecar") left.append(...sidecarTab(m).filter(Boolean));
  else left.append(...overviewTab(m).filter(Boolean));

  const r = m.requirements || {};
  const facts = [
    ["Version", m.version],
    ["Status", cap(m.status)],
    ["Category", `${CATEGORY[m.category]} · ${m.subcategory}`],
    ["System", m.retrobat.systemId],
    ["Emulators", m.retrobat.emulators.map((e) => e.name).join(", ")],
    ["ROM types", m.retrobat.romExtensions.join(" ")],
    ["BIOS / keys", m.retrobat.requiresBios ? "You supply them" : "Not needed"],
    r.minRamGb && ["Memory", `${r.minRamGb} GB or more`],
    r.minVramGb && ["Video memory", `${r.minVramGb} GB or more`],
  ].filter(Boolean);

  const right = el("aside", { class: "panel" },
    el("dl", { class: "facts" }, facts.map(([k, v]) => el("div", {}, el("dt", {}, k), el("dd", {}, v)))));

  return [hero, tabs, el("div", { class: "detail-body" }, left, right)];
}

function installButton(m, setTab) {
  const busy = state.job && !state.job.done;
  if (!state.retrobatOk) {
    return el("button", { class: "btn primary big", type: "button", on: { click: () => go({ page: "settings" }) } },
      icon("folder"), "Connect RetroBat");
  }
  const have = state.installed.get(m.id);
  return el("div", { class: "cta-stack" },
    el("button", {
      class: "btn primary big", type: "button", disabled: busy,
      on: { click: () => { setTab("overview"); startInstall(m); } },
    }, icon("download"), busy && state.job.id === m.id ? "Installing…" : have ? "Update" : "Install"),
    have && el("small", { class: "note" }, `Installed: ${have.emulators.map((e) => `${e.id} ${e.version}`).join(", ")}`),
    el("button", { class: "btn", type: "button", on: { click: () => setTab("plan") } }, icon("plan"), "What it changes"));
}

function overviewTab(m) {
  return [
    jobPanel(m),
    el("div", { class: "panel stats" },
      el("div", {}, el("small", {}, "Version"), el("strong", {}, m.version)),
      el("div", {}, el("small", {}, "Status"), el("strong", {}, cap(m.status))),
      el("div", {}, el("small", {}, "System"), el("strong", {}, m.retrobat.systemId))),
    el("div", { class: "panel" },
      el("h3", {}, "About"),
      el("p", {}, m.description || "No description yet."),
      el("p", { class: "note" }, `Adds a “${m.retrobat.systemId}” system to EmulationStation through RUA's own es_systems_rua.cfg.`)),
    emulatorsPanel(m),
    biosPanel(m),
    m.warnings.length > 0 && el("div", { class: "panel" },
      el("h3", {}, "Before you install"),
      el("ul", { class: "warn-list" }, m.warnings.map((w) => el("li", {}, icon("alert"), el("span", {}, w))))),
  ];
}

// Where the player puts keys, firmware and such: each bios folder an
// emulator takes files from, with the files it takes.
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
  return el("div", { class: "panel" },
    el("h3", {}, "Keys and firmware"),
    el("p", {}, `Put your own files in RetroBat's bios folder. RUA gives them to ${who} before every game, so they live in one place.`),
    el("dl", { class: "facts" }, [...folders].map(([dir, files]) =>
      el("div", {}, el("dt", {}, dir.replaceAll("/", "\\")), el("dd", {}, [...files].join(", "))))));
}

function sourceText(src) {
  if (src.type !== "github-release") return src.type.replace("-", " ");
  return `${src.repo} on GitHub, newest ${src.prerelease ? "build" : "release"}`;
}

function emulatorsPanel(m) {
  const sys = m.retrobat.systemId;
  const many = m.retrobat.emulators.length > 1;
  return el("div", { class: "panel" },
    el("h3", {}, many ? `${m.retrobat.emulators.length} emulators` : "Emulator"),
    many && el("p", { class: "note" },
      `${m.retrobat.emulators[0].name} runs games unless you pick another in EmulationStation, for the whole system or for one game.`),
    el("div", { class: "emu-list" }, m.retrobat.emulators.map((e, i) =>
      el("div", { class: "emu" },
        el("div", { class: "emu-head" },
          el("strong", {}, e.name),
          i === 0 && many && el("span", { class: "tag" }, "Default"),
          el("span", { class: "emu-ver" }, /^\d/.test(e.version) ? `v${e.version}` : cap(e.version))),
        el("dl", { class: "facts" }, [
          ["Folder", e.emulatorDir],
          ["Program", e.executable],
          ["Saves & settings", e.dataDir ? `${e.emulatorDir}/${e.dataDir}` : "The emulator's own"],
          ["Download", sourceText(e.source)],
        ].map(([k, v]) => el("div", {}, el("dt", {}, k), el("dd", {}, v))))))));
}

function planTab(m) {
  if (!state.retrobatOk) {
    return [emptyState("folder", "Connect your RetroBat first",
      "The install plan lists the exact folders and files RUA would create in it.",
      el("button", { class: "btn primary", type: "button", on: { click: () => go({ page: "settings" }) } }, "Set folder"))];
  }
  const box = el("div", { class: "panel" }, el("p", { class: "note" }, "Working out the plan…"));
  call("preview_install_plan", { retrobatRoot: state.retrobatRoot, manifestJson: JSON.stringify(m) })
    .then((p) => {
      box.replaceChildren(...[
        el("h3", {}, "What installing would do"),
        el("p", { class: "note" }, "A dry run: nothing has been changed."),
        el("h3", { style: { marginTop: "16px" } }, "Folders"),
        el("ul", { class: "plan-list" }, p.directoriesToCreate.map((d) => el("li", { class: "mono" }, d))),
        el("h3", {}, "Files"),
        el("ul", { class: "plan-list" }, p.filesToWrite.map((f) =>
          el("li", {}, el("span", { class: "mono" }, f.path), el("small", {}, f.purpose)))),
        p.backupRequired && el("p", {}, "An existing copy is backed up first, so you can roll back."),
        p.warnings.length > 0 && el("ul", { class: "warn-list" }, p.warnings.map((w) => el("li", {}, icon("alert"), el("span", {}, w)))),
      ].filter(Boolean));
    })
    .catch((e) => box.replaceChildren(el("p", { class: "bad" }, errorText(e))));
  return [box];
}

function sidecarTab(m) {
  const pre = el("pre", { class: "code" }, "…");
  call("preview_sidecar_cfg", { manifestsJson: JSON.stringify([m]) })
    .then((xml) => (pre.textContent = xml))
    .catch((e) => (pre.textContent = errorText(e)));
  return [el("div", { class: "panel" },
    el("h3", {}, "EmulationStation system entry"),
    el("p", { class: "note" }, "What RUA adds to es_systems_rua.cfg for this add-on. RetroBat's own es_systems.cfg is never edited."),
    pre)];
}

function libraryPage() {
  const head = [el("h1", { class: "page-title" }, "Library"), el("p", { class: "page-sub" }, "Add-ons installed with RUA.")];
  if (state.installed.size === 0) {
    return [...head, emptyState("library", "Nothing installed yet",
      state.retrobatOk ? "Install an add-on from the catalog and it shows up here." : "Connect your RetroBat in Settings first.",
      el("button", { class: "btn primary", type: "button", on: { click: () => go({ page: "catalog" }) } }, "Browse the catalog"))];
  }
  return [...head, el("div", { class: "lib-list" }, [...state.installed.values()].map((a) =>
    el("button", { class: "panel lib-item", type: "button", on: { click: () => go({ page: "addon", id: a.manifest.id, tab: "overview" }) } },
      el("div", {},
        el("strong", {}, a.manifest.name),
        el("small", { class: "note" }, `${a.manifest.retrobat.systemId} system · installed ${new Date(a.installedAt * 1000).toLocaleString()}`)),
      el("dl", { class: "facts" }, a.emulators.map((e) =>
        el("div", {}, el("dt", {}, e.id), el("dd", {}, e.version)))))))];
}

function updatesPage() {
  return [
    el("h1", { class: "page-title" }, "Updates"),
    el("p", { class: "page-sub" }, "New versions of the add-ons you installed."),
    emptyState("download", "You're up to date", "Nothing installed with RUA yet."),
  ];
}

function settingsPage() {
  const input = el("input", { type: "text", value: state.retrobatRoot, placeholder: "C:\\RetroBat", spellcheck: false });
  const note = el("p", { class: "note", style: { margin: "10px 0 0" } });
  const save = async () => {
    state.retrobatRoot = input.value.trim();
    localStorage.setItem("rua.retrobatRoot", state.retrobatRoot);
    await checkRetroBat();
    await loadInstalled();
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
  ];
}

// ---------------------------------------------------------------- shell

const NAV = [
  ["home", "Home", "home"],
  ["catalog", "Catalog", "search"],
  ["library", "Library", "library"],
  ["updates", "Updates", "download"],
];

function drawNav() {
  const current = state.route.page === "addon" ? (state.history.at(-1)?.page || "home") : state.route.page;
  document.getElementById("nav").replaceChildren(...NAV.map(([page, label, ic]) =>
    el("button", {
      class: "nav-item" + (current === page ? " active" : ""),
      type: "button",
      on: { click: () => { state.history = []; go({ page }, { remember: false }); } },
    }, icon(ic), label)));
  const settings = document.getElementById("settings-link");
  settings.classList.toggle("active", current === "settings");
}

function render() {
  drawNav();
  const r = state.route;
  const page = {
    home: homePage,
    catalog: catalogPage,
    library: libraryPage,
    updates: updatesPage,
    settings: settingsPage,
    addon: () => addonPage(r),
  }[r.page] || homePage;
  mainEl.replaceChildren(...page().flat(Infinity).filter(Boolean));
}

// Sidebar footer buttons get their icons once
for (const b of document.querySelectorAll("[data-icon]")) b.prepend(icon(b.dataset.icon));
document.getElementById("settings-link").addEventListener("click", () => { state.history = []; go({ page: "settings" }, { remember: false }); });
document.getElementById("retrobat-chip").addEventListener("click", () => { state.history = []; go({ page: "settings" }, { remember: false }); });
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && state.route.page === "addon") back();
});

(async () => {
  try {
    state.manifests = await call("list_bundled_manifests");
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
})();
