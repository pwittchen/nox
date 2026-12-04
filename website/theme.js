// Page theme, shared by every page: System (default) → Light → Dark, persisted in localStorage.
// The inline script in each page's <head> applies the saved choice before first paint.
const root = document.documentElement;
const toggle = document.querySelector(".theme-toggle");
const MODES = ["system", "light", "dark"];
const LABELS = { system: "System", light: "Light", dark: "Dark" };
const darkQuery = matchMedia("(prefers-color-scheme: dark)");
const listeners = [];

function currentMode() {
  const t = root.dataset.theme;
  return t === "light" || t === "dark" ? t : "system";
}

export function pageIsDark() {
  const mode = currentMode();
  return mode === "dark" || (mode === "system" && darkQuery.matches);
}

// Calls `fn` now and whenever the page switches between light and dark.
export function onThemeChange(fn) {
  listeners.push(fn);
  fn();
}

function applyMode(mode) {
  if (mode === "system") delete root.dataset.theme;
  else root.dataset.theme = mode;
  try {
    if (mode === "system") localStorage.removeItem("nox-theme");
    else localStorage.setItem("nox-theme", mode);
  } catch {}
  toggle.dataset.mode = mode;
  toggle.title = toggle.ariaLabel = `Theme: ${LABELS[mode]}`;
  listeners.forEach((fn) => fn());
}

toggle.addEventListener("click", () => {
  applyMode(MODES[(MODES.indexOf(currentMode()) + 1) % MODES.length]);
});
darkQuery.addEventListener("change", () => listeners.forEach((fn) => fn()));

applyMode(currentMode());
