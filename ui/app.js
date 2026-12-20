// Starter UI shell: switches views and toggles Big Picture. Talking to the
// Rust core (commands.rs) comes once the Tauri app is wired up.

const titles = {
  games: "Games",
  utilities: "Utilities",
  developer: "Developer",
  installed: "Installed",
  updates: "Updates",
  settings: "Settings",
};

const tabs = [...document.querySelectorAll(".tab")];

function show(view) {
  for (const t of tabs) t.classList.toggle("active", t.dataset.view === view);
  document.getElementById("view-title").textContent = titles[view] ?? view;
}

for (const t of tabs) t.addEventListener("click", () => show(t.dataset.view));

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
