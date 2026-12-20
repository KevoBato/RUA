// RUA UI: lists the add-ons from the Rust core (commands.rs), remembers the
// RetroBat folder, and shows dry-run install plans. Nothing here writes to
// disk yet: installing comes later.
//
// Data from manifests is only ever set with textContent, never as HTML.

const invoke = window.__TAURI__?.core?.invoke;

const titles = {
  games: "Games",
  utilities: "Utilities",
  developer: "Developer",
  installed: "Installed",
  updates: "Updates",
  settings: "Settings",
};

const state = {
  view: "games",
  manifests: [],
  retrobatRoot: localStorage.getItem("rua.retrobatRoot") || "",
  retrobatOk: false,
};

const viewEl = document.getElementById("view");
const tabs = [...document.querySelectorAll(".tab")];

// ---------------------------------------------------------------- helpers

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k === "class") node.className = v;
    else if (k === "on") for (const [ev, fn] of Object.entries(v)) node.addEventListener(ev, fn);
    else node[k] = v;
  }
  for (const c of children.flat()) {
    if (c == null || c === false) continue;
    node.append(c instanceof Node ? c : document.createTextNode(String(c)));
  }
  return node;
}

async function call(cmd, args) {
  if (!invoke) throw new Error("Open this page in the RUA app: the Rust core is not reachable in a browser.");
  return invoke(cmd, args);
}

function errorText(e) {
  return typeof e === "string" ? e : e?.message || String(e);
}

// ---------------------------------------------------------------- RetroBat folder

async function checkRetroBat() {
  const status = document.getElementById("retrobat-status");
  if (!state.retrobatRoot) {
    state.retrobatOk = false;
    status.textContent = "RetroBat: Not connected";
    status.className = "status";
    return;
  }
  try {
    state.retrobatOk = await call("detect_retrobat_install", { path: state.retrobatRoot });
  } catch {
    state.retrobatOk = false;
  }
  status.textContent = state.retrobatOk
    ? `RetroBat: ${state.retrobatRoot}`
    : `RetroBat: not found at ${state.retrobatRoot}`;
  status.className = state.retrobatOk ? "status ok" : "status bad";
}

// ---------------------------------------------------------------- views

function addonCard(m) {
  const plan = el("div", { class: "plan" });
  const req = m.requirements || {};
  const needs = [
    req.os && req.os,
    req.minRamGb && `${req.minRamGb} GB RAM`,
    req.minVramGb && `${req.minVramGb} GB VRAM`,
  ].filter(Boolean);

  return el("article", { class: "card" },
    el("header", {},
      el("h2", {}, m.name),
      el("span", { class: `badge ${m.status}` }, m.status)),
    el("p", { class: "meta" }, `${m.subcategory} · v${m.version} · system “${m.retrobat.systemId}”`),
    m.description && el("p", {}, m.description),
    needs.length > 0 && el("p", { class: "meta" }, `Needs: ${needs.join(", ")}`),
    m.warnings?.length > 0 && el("ul", { class: "warnings" }, m.warnings.map((w) => el("li", {}, w))),
    el("div", { class: "actions" },
      el("button", {
        class: "primary",
        textContent: "Preview install",
        on: { click: () => showPlan(m, plan) },
      })),
    plan);
}

async function showPlan(m, box) {
  box.replaceChildren();
  if (!state.retrobatOk) {
    box.append(el("p", { class: "bad" }, "Set your RetroBat folder in Settings first."));
    return;
  }
  try {
    const p = await call("preview_install_plan", {
      retrobatRoot: state.retrobatRoot,
      manifestJson: JSON.stringify(m),
    });
    box.append(
      el("h3", {}, "Install plan (nothing has been changed)"),
      el("p", { class: "meta" }, "Folders to create:"),
      el("ul", {}, p.directoriesToCreate.map((d) => el("li", { class: "mono" }, d))),
      el("p", { class: "meta" }, "Files to write:"),
      el("ul", {}, p.filesToWrite.map((f) => el("li", {}, el("span", { class: "mono" }, f.path), ` — ${f.purpose}`))),
      p.backupRequired && el("p", {}, "An existing copy will be backed up first."),
      p.warnings.length > 0 && el("ul", { class: "warnings" }, p.warnings.map((w) => el("li", {}, w))));
  } catch (e) {
    box.append(el("p", { class: "bad" }, errorText(e)));
  }
}

function catalogView(category) {
  const list = state.manifests.filter((m) => m.category === category);
  if (list.length === 0) return [el("p", { class: "empty" }, "No add-ons here yet.")];
  return [el("div", { class: "cards" }, list.map(addonCard))];
}

function developerView() {
  const out = el("pre", { class: "code" });
  return [
    ...catalogView("developer"),
    el("h2", {}, "Sidecar preview"),
    el("p", { class: "meta" }, "The es_systems_rua.cfg RUA would write for every add-on listed here."),
    el("div", { class: "actions" },
      el("button", {
        textContent: "Generate preview",
        on: {
          click: async () => {
            try {
              out.textContent = await call("preview_sidecar_cfg", { manifestsJson: JSON.stringify(state.manifests) });
            } catch (e) {
              out.textContent = errorText(e);
            }
          },
        },
      })),
    out,
  ];
}

function settingsView() {
  const input = el("input", {
    type: "text",
    value: state.retrobatRoot,
    placeholder: "C:\\RetroBat",
    spellcheck: false,
  });
  const note = el("p", { class: "meta" });
  const save = async () => {
    state.retrobatRoot = input.value.trim();
    localStorage.setItem("rua.retrobatRoot", state.retrobatRoot);
    await checkRetroBat();
    note.textContent = state.retrobatOk
      ? "Found RetroBat."
      : "No RetroBat here: the folder needs retrobat.exe and an emulationstation folder.";
  };
  input.addEventListener("keydown", (e) => e.key === "Enter" && save());
  return [
    el("label", { class: "field" },
      el("span", {}, "RetroBat folder"),
      el("div", { class: "row" }, input, el("button", { class: "primary", textContent: "Check", on: { click: save } }))),
    note,
  ];
}

function render() {
  for (const t of tabs) t.classList.toggle("active", t.dataset.view === state.view);
  const body = {
    games: () => catalogView("games"),
    utilities: () => catalogView("utilities"),
    developer: developerView,
    installed: () => [el("p", { class: "empty" }, "Nothing installed with RUA yet.")],
    updates: () => [el("p", { class: "empty" }, "No updates.")],
    settings: settingsView,
  }[state.view]();
  viewEl.replaceChildren(el("h1", {}, titles[state.view]), ...body);
}

// ---------------------------------------------------------------- start

for (const t of tabs) {
  t.addEventListener("click", () => {
    state.view = t.dataset.view;
    render();
  });
}

function toggleBigPicture() {
  document.body.classList.toggle("big");
}

document.getElementById("big-picture").addEventListener("click", toggleBigPicture);
document.addEventListener("keydown", (e) => {
  if (e.key === "F11") {
    e.preventDefault();
    toggleBigPicture();
  }
});

(async () => {
  try {
    state.manifests = await call("list_bundled_manifests");
  } catch (e) {
    viewEl.replaceChildren(el("h1", {}, "Games"), el("p", { class: "bad" }, errorText(e)));
    return;
  }
  await checkRetroBat();
  render();
})();
