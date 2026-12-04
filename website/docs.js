import "./theme.js";

const side = document.querySelector(".docs-side");
const menu = document.querySelector(".docs-menu");
const menuCurrent = document.querySelector(".docs-menu-current");
const filter = document.querySelector(".docs-filter input");
const links = [...document.querySelectorAll(".docs-toc a")];
const byId = new Map(links.map((a) => [a.hash.slice(1), a]));

// ---------------------------------------------------------------------------------------------
// Syntax colors for the code blocks (data-lang="toml" | "sh"), in the page's ANSI tokens.
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const span = (cls, s) => `<span class="${cls}">${esc(s)}</span>`;

// Strings ("…", '…') and a trailing # comment; `commentAt` says where a # starts a comment.
function tokenize(line, commentAt, plain) {
  let out = "";
  let i = 0;
  let buf = "";
  const flush = () => {
    out += plain(buf);
    buf = "";
  };
  while (i < line.length) {
    const ch = line[i];
    if (ch === '"' || ch === "'") {
      let j = i + 1;
      while (j < line.length && line[j] !== ch) j += line[j] === "\\" && ch === '"' ? 2 : 1;
      flush();
      out += span("c-str", line.slice(i, j + 1));
      i = j + 1;
    } else if (ch === "#" && commentAt(line, i)) {
      flush();
      out += span("c-com", line.slice(i));
      return out;
    } else {
      buf += ch;
      i++;
    }
  }
  flush();
  return out;
}

function toml(line) {
  if (/^\s*\[/.test(line) && !line.includes("=")) {
    const m = line.match(/^(\s*\[\[?[^\]]*\]\]?)(.*)$/);
    if (m) return span("c-sec", m[1]) + tokenize(m[2], () => true, esc);
  }
  return tokenize(line, () => true, (s) =>
    esc(s).replace(/(=\s*|\[|,\s*)(-?\d[\d_.]*|true|false)\b/g, '$1<span class="c-num">$2</span>'),
  );
}

function sh(line) {
  const m = line.match(/^(\$ )(.*)$/);
  const body = m ? m[2] : line;
  const html = tokenize(body, (s, i) => i === 0 || /\s/.test(s[i - 1]), esc);
  if (m) return `<span class="c-prompt">$</span> ${html}`;
  // a line without a prompt: a comment, or output
  return /^\s*#/.test(line) ? html : `<span class="c-muted">${html}</span>`;
}

document.querySelectorAll("pre[data-lang]").forEach((pre) => {
  const code = pre.querySelector("code");
  const fn = pre.dataset.lang === "toml" ? toml : sh;
  // A one-liner (an install command) gets a prompt without being written with one.
  const lines = code.textContent.split("\n");
  code.innerHTML = lines
    .map((l) => (pre.dataset.lang === "sh" && lines.length === 1 ? sh(`$ ${l}`) : fn(l)))
    .join("\n");
});

// CLI synopses wrap between words only, never inside `--last-output`.
document.querySelectorAll(".docs-cli td:first-child code").forEach((code) => {
  code.innerHTML = code.textContent
    .split(" ")
    .map((w) => `<span class="cmd-w">${esc(w)}</span>`)
    .join(" ");
});

// ---------------------------------------------------------------------------------------------
// Copy buttons on code blocks. Shell blocks copy only the commands, without prompts and output.
const COPY_ICONS =
  '<svg class="icon-copy" viewBox="0 0 16 16" aria-hidden="true"><rect x="5.5" y="5.5" width="8" height="8" rx="1.5"/><path d="M10.5 3.5v-.5a1 1 0 0 0-1-1h-6a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h.5"/></svg>' +
  '<svg class="icon-check" viewBox="0 0 16 16" aria-hidden="true"><path d="m3 8.5 3.5 3.5L13 4.5"/></svg>';

function copyText(pre) {
  const text = pre.querySelector("code").textContent;
  if (pre.dataset.lang !== "sh") return text;
  const lines = text.split("\n");
  if (lines.length === 1) return text.replace(/^\$ /, "");
  return lines
    .filter((l) => l.startsWith("$ "))
    .map((l) => l.slice(2).replace(/\s+#.*$/, ""))
    .join("\n");
}

document.querySelectorAll("pre.code, .code-window").forEach((block) => {
  const pre = block.matches("pre") ? block : block.querySelector("pre");
  const button = document.createElement("button");
  button.type = "button";
  button.className = "copy-btn";
  button.ariaLabel = "Copy";
  button.title = "Copy";
  button.innerHTML = COPY_ICONS;
  let timer;
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(copyText(pre));
    } catch {
      return;
    }
    button.classList.add("copied");
    clearTimeout(timer);
    timer = setTimeout(() => button.classList.remove("copied"), 1500);
  });
  (block.matches("pre") ? block : block.querySelector(".cli-bar")).append(button);
});

// ---------------------------------------------------------------------------------------------
// Scroll spy: the section at the top of the reading column is marked in the contents.
const sections = [...document.querySelectorAll("section.doc")];
let current = null;

function setCurrent(id) {
  if (id === current) return;
  current = id;
  links.forEach((a) => a.classList.toggle("active", a.hash === `#${id}`));
  const link = byId.get(id);
  menuCurrent.textContent = link ? link.textContent : "";
  // Keep the active entry in view inside the sidebar (wide screens only).
  if (link && getComputedStyle(menu).display === "none") {
    const s = side.getBoundingClientRect();
    const l = link.getBoundingClientRect();
    if (l.top < s.top + 60 || l.bottom > s.bottom - 20) {
      side.scrollTo({ top: side.scrollTop + l.top - s.top - s.height / 3 });
    }
  }
}

function spy() {
  const line = Math.min(innerHeight * 0.3, 220);
  let id = sections[0].id;
  for (const s of sections) {
    if (s.getBoundingClientRect().top - line <= 0) id = s.id;
    else break;
  }
  // At the very bottom, the last section wins even if it is short.
  if (innerHeight + scrollY >= document.documentElement.scrollHeight - 4) id = sections.at(-1).id;
  setCurrent(id);
}

let ticking = false;
addEventListener(
  "scroll",
  () => {
    if (ticking) return;
    ticking = true;
    requestAnimationFrame(() => {
      ticking = false;
      spy();
    });
  },
  { passive: true },
);
addEventListener("resize", spy);
spy();

// ---------------------------------------------------------------------------------------------
// Narrow screens: the contents open from the sticky bar and close on a pick.
function setMenu(open) {
  side.classList.toggle("open", open);
  menu.setAttribute("aria-expanded", String(open));
  document.body.style.overflow = open ? "hidden" : "";
}
menu.addEventListener("click", () => setMenu(!side.classList.contains("open")));
links.forEach((a) => a.addEventListener("click", () => setMenu(false)));
addEventListener("keydown", (e) => {
  if (e.key === "Escape" && side.classList.contains("open")) setMenu(false);
});

// ---------------------------------------------------------------------------------------------
// Filter the contents: by entry title and by the words of its section. "/" focuses it; Enter
// jumps to the first match.
const sectionText = new Map(sections.map((s) => [s.id, s.textContent.toLowerCase()]));
const empty = document.createElement("p");
empty.className = "docs-toc-empty";
empty.textContent = "no matches";
empty.hidden = true;
document.querySelector(".docs-toc").append(empty);

function applyFilter() {
  const q = filter.value.trim().toLowerCase();
  let any = false;
  document.querySelectorAll(".docs-toc ul").forEach((ul) => {
    let shown = 0;
    ul.querySelectorAll("li").forEach((li) => {
      const a = li.querySelector("a");
      const id = a.hash.slice(1);
      const hit = !q || a.textContent.toLowerCase().includes(q) || sectionText.get(id)?.includes(q);
      li.classList.toggle("filtered-out", !hit);
      if (hit) shown++;
    });
    ul.classList.toggle("filtered-out", shown === 0);
    ul.previousElementSibling.classList.toggle("filtered-out", shown === 0);
    if (shown) any = true;
  });
  empty.hidden = any;
}

filter.addEventListener("input", applyFilter);
filter.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    const first = links.find((a) => !a.closest("li").classList.contains("filtered-out"));
    if (first) {
      first.click();
      filter.blur();
    }
  } else if (e.key === "Escape") {
    filter.value = "";
    applyFilter();
    filter.blur();
  }
});
addEventListener("keydown", (e) => {
  if (e.key !== "/" || e.metaKey || e.ctrlKey || e.altKey) return;
  if (e.target.closest("input, textarea, [contenteditable]")) return;
  e.preventDefault();
  if (getComputedStyle(menu).display !== "none") setMenu(true);
  filter.focus();
});
