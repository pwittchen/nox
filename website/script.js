import { onThemeChange, pageIsDark } from "./theme.js";

const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ---------------------------------------------------------------------------------------------
// Theme palettes of the window preview: the built-in `nox` palette and a few of the bundled
// themes (themes/*.toml); the caption says there are more. Nord is dark only.
const THEMES = {
  nox: {
    dark: {
      bg: "#18191b", "bg-sidebar": "#1c1d20", "bg-elevated": "#2a2b2f", text: "#e6e6e8", "text-muted": "#8a8a8f",
      border: "#2a2a2e", accent: "#22d3ee",
      ansi: { red: "#f07178", green: "#8bd49c", yellow: "#e6c07b", blue: "#6cb6ff", magenta: "#f075c1", cyan: "#5ccfe6" },
    },
    light: {
      bg: "#ffffff", "bg-sidebar": "#f7f7f8", "bg-elevated": "#efeff1", text: "#1d1d1f", "text-muted": "#8a8a8e",
      border: "#e6e6e8", accent: "#0891b2",
      ansi: { red: "#c4262e", green: "#18792f", yellow: "#8a6a00", blue: "#0b63ce", magenta: "#a5307f", cyan: "#0a7a8c" },
    },
  },
  catppuccin: {
    dark: {
      bg: "#1e1e2e", "bg-sidebar": "#181825", text: "#cdd6f4", "text-muted": "#9399b2", border: "#313244", accent: "#cba6f7",
      ansi: { red: "#f38ba8", green: "#a6e3a1", yellow: "#f9e2af", blue: "#89b4fa", magenta: "#f5c2e7", cyan: "#94e2d5" },
    },
    light: {
      bg: "#eff1f5", "bg-sidebar": "#e6e9ef", text: "#4c4f69", "text-muted": "#6c6f85", border: "#ccd0da", accent: "#8839ef",
      ansi: { red: "#d20f39", green: "#40a02b", yellow: "#df8e1d", blue: "#1e66f5", magenta: "#ea76cb", cyan: "#179299" },
    },
  },
  gruvbox: {
    dark: {
      bg: "#282828", "bg-sidebar": "#1d2021", text: "#ebdbb2", "text-muted": "#928374", border: "#3c3836", accent: "#83a598",
      ansi: { red: "#cc241d", green: "#98971a", yellow: "#d79921", blue: "#458588", magenta: "#b16286", cyan: "#689d6a" },
    },
    light: {
      bg: "#fbf1c7", "bg-sidebar": "#ebdbb2", text: "#3c3836", "text-muted": "#928374", border: "#d5c4a1", accent: "#076678",
      ansi: { red: "#cc241d", green: "#98971a", yellow: "#d79921", blue: "#458588", magenta: "#b16286", cyan: "#689d6a" },
    },
  },
  nord: {
    dark: {
      bg: "#2e3440", "bg-sidebar": "#3b4252", text: "#d8dee9", "text-muted": "#7b88a1", border: "#434c5e", accent: "#88c0d0",
      ansi: { red: "#bf616a", green: "#a3be8c", yellow: "#ebcb8b", blue: "#81a1c1", magenta: "#b48ead", cyan: "#88c0d0" },
    },
  },
  "rose-pine": {
    dark: {
      bg: "#191724", "bg-sidebar": "#1f1d2e", text: "#e0def4", "text-muted": "#908caa", border: "#26233a", accent: "#c4a7e7",
      ansi: { red: "#eb6f92", green: "#31748f", yellow: "#f6c177", blue: "#9ccfd8", magenta: "#c4a7e7", cyan: "#ebbcba" },
    },
    light: {
      bg: "#faf4ed", "bg-sidebar": "#fffaf3", text: "#575279", "text-muted": "#797593", border: "#f2e9e1", accent: "#907aa9",
      ansi: { red: "#b4637a", green: "#286983", yellow: "#ea9d34", blue: "#56949f", magenta: "#907aa9", cyan: "#d7827e" },
    },
  },
  solarized: {
    dark: {
      bg: "#002b36", "bg-sidebar": "#073642", text: "#839496", "text-muted": "#586e75", border: "#073642", accent: "#268bd2",
      ansi: { red: "#dc322f", green: "#859900", yellow: "#b58900", blue: "#268bd2", magenta: "#d33682", cyan: "#2aa198" },
    },
    light: {
      bg: "#fdf6e3", "bg-sidebar": "#eee8d5", text: "#657b83", "text-muted": "#93a1a1", border: "#eee8d5", accent: "#268bd2",
      ansi: { red: "#dc322f", green: "#859900", yellow: "#b58900", blue: "#268bd2", magenta: "#d33682", cyan: "#2aa198" },
    },
  },
  "tokyo-night": {
    dark: {
      bg: "#1a1b26", "bg-sidebar": "#16161e", text: "#c0caf5", "text-muted": "#737aa2", border: "#292e42", accent: "#7aa2f7",
      ansi: { red: "#f7768e", green: "#9ece6a", yellow: "#e0af68", blue: "#7aa2f7", magenta: "#bb9af7", cyan: "#7dcfff" },
    },
    light: {
      bg: "#e1e2e7", "bg-sidebar": "#e9e9ed", text: "#3760bf", "text-muted": "#68709a", border: "#c4c8da", accent: "#2e7de9",
      ansi: { red: "#f52a65", green: "#587539", yellow: "#8c6c3e", blue: "#2e7de9", magenta: "#9854f1", cyan: "#007197" },
    },
  },
};

const term = document.getElementById("term");
let themeName = "nox";

function applyTermTheme() {
  const theme = THEMES[themeName];
  const dark = pageIsDark() || !theme.light;
  const v = dark ? theme.dark : theme.light;
  const a = v.ansi;
  // Like the app (nox_theme::derive_bg_elevated): without its own bg-elevated a theme gets bg
  // slightly lighter in dark variants and darker in light ones.
  const elevated = v["bg-elevated"] ?? `color-mix(in srgb, ${dark ? "white 7%" : "black 6%"}, ${v.bg})`;
  const vars = {
    "--t-bg": v.bg, "--t-sidebar": v["bg-sidebar"] ?? v.bg, "--t-fg": v.text,
    "--t-muted": v["text-muted"], "--t-border": v.border, "--t-accent": v.accent,
    "--t-red": a.red, "--t-green": a.green, "--t-yellow": a.yellow,
    "--t-blue": a.blue, "--t-magenta": a.magenta, "--t-cyan": a.cyan,
    "--t-elevated": elevated,
  };
  for (const [k, val] of Object.entries(vars)) term.style.setProperty(k, val);
}

// Theme chips under the window: a click repaints the preview in that theme.
const chips = document.getElementById("theme-chips");
for (const name of Object.keys(THEMES)) {
  const chip = document.createElement("button");
  chip.type = "button";
  chip.className = "theme-chip";
  chip.setAttribute("role", "radio");
  chip.setAttribute("aria-checked", String(name === themeName));
  chip.style.setProperty("--a", THEMES[name].dark.accent);
  chip.innerHTML = `<i></i>${name}`;
  chip.addEventListener("click", () => {
    themeName = name;
    chips.querySelectorAll(".theme-chip").forEach((c) => c.setAttribute("aria-checked", String(c === chip)));
    applyTermTheme();
  });
  chips.append(chip);
}

onThemeChange(applyTermTheme);

// ---------------------------------------------------------------------------------------------
// Install command: a click copies it.
document.querySelectorAll(".install-cmd").forEach((button) => {
  const label = button.ariaLabel;
  let timer;
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(button.querySelector("code").textContent);
    } catch {
      return;
    }
    button.classList.add("copied");
    button.ariaLabel = "Copied";
    clearTimeout(timer);
    timer = setTimeout(() => {
      button.classList.remove("copied");
      button.ariaLabel = label;
    }, 1500);
  });
});

// ---------------------------------------------------------------------------------------------
// Scroll reveal, staggered within each section.
document.querySelectorAll("section").forEach((section) => {
  section.querySelectorAll(".reveal").forEach((el, i) => {
    el.style.setProperty("--delay", `${Math.min(i, 6) * 70}ms`);
  });
});

const observer = new IntersectionObserver(
  (entries) => {
    for (const entry of entries) {
      if (entry.isIntersecting) {
        entry.target.classList.add("in");
        entry.target.addEventListener("transitionend", () => entry.target.classList.add("done"), { once: true });
        observer.unobserve(entry.target);
      }
    }
  },
  { threshold: 0.12, rootMargin: "0px 0px -40px 0px" },
);
document.querySelectorAll(".reveal").forEach((el) => observer.observe(el));
observer.observe(document.querySelector(".showcase"));

// Cards light up under the cursor (style.css, .card::before): one listener for the whole page.
document.addEventListener("pointermove", (e) => {
  const card = e.target instanceof Element && e.target.closest(".card");
  if (!card) return;
  const r = card.getBoundingClientRect();
  card.style.setProperty("--mx", `${e.clientX - r.left}px`);
  card.style.setProperty("--my", `${e.clientY - r.top}px`);
});

// ---------------------------------------------------------------------------------------------
// Hero tagline types itself out.
const typed = document.querySelector(".typed");
if (typed && !reducedMotion) {
  const text = typed.dataset.type;
  typed.textContent = "";
  (async () => {
    await sleep(700);
    for (const ch of text) {
      typed.textContent += ch;
      await sleep(55 + Math.random() * 70);
    }
    await sleep(400);
    document.querySelector(".block-cursor").style.visibility = "hidden";
  })();
} else {
  document.querySelector(".block-cursor").style.visibility = "hidden";
}

// ---------------------------------------------------------------------------------------------
// Window preview: each pane plays a little script, in a loop, while it's on screen.
// The prompt from the screenshots: cwd, branch and the time on one line, `❯` on the next.
const clock = () => new Date().toTimeString().slice(0, 8);
const promptTop = () =>
  `<span class="pl"><span><span class="b">~/dev/nox</span> <span class="m">feat/stream*</span></span><span class="m">${clock()}</span></span>`;
const PS = '<span class="k">❯</span> ';

// Live agent state in the pane header and the tab's status dot (SPEC.md §4.2, §7.12).
const agentState = document.getElementById("agent-state");
const tabDot = document.getElementById("tab1-dot");
const mail = document.getElementById("mail");
let workingFor = null; // seconds, counted only while the animation runs
function setAgent(state) {
  workingFor = state === "working" ? 2 : null;
  agentState.classList.toggle("idle", state !== "working");
  agentState.textContent = state === "working" ? "working · 2s" : "idle";
  tabDot.className = state === "working" ? "tdot running" : "tdot";
}
setInterval(() => {
  if (workingFor === null || !running()) return;
  const s = ++workingFor;
  agentState.textContent = `working · ${s >= 60 ? `${Math.floor(s / 60)}m ${s % 60}s` : `${s}s`}`;
}, 1000);

// Steps: ["cmd", text] a shell prompt + typed command, ["in", prefixHtml, text, cls] typed input,
// ["out", html] a line, ["wait", ms], ["agent", state], ["mail", n], ["clear"] ends the loop.
const SCRIPTS = {
  agent: [
    ["agent", "idle"],
    ["out", '<span class="ct">✳</span> <b>Claude Code</b> <span class="m">· ~/dev/nox</span>'],
    ["out", ""],
    ["in", PS, "stream PTY output in chunks, keep the tests green", "u"],
    ["agent", "working"],
    ["out", ""],
    ["wait", 500],
    ["out", "● I'll read the PTY reader first, then claim the crate."],
    ["out", ""],
    ["out", '<span class="m">  Read 2 files</span>'],
    ["wait", 700],
    ["out", ""],
    ["out", '● Bash(nox claim crates/nox_terminal/ -m "streaming")'],
    ["out", '<span class="m">  ⎿ </span><span class="g">claimed</span>'],
    ["wait", 900],
    ["out", ""],
    ["out", '● Update(pty.rs) <span class="g">+42</span> <span class="r">−17</span>'],
    ["wait", 700],
    ["out", '● Update(reader.rs) <span class="g">+18</span> <span class="r">−4</span>'],
    ["wait", 900],
    ["out", ""],
    ["out", "● Bash(nox spawn --split below -- cargo test)"],
    ["wait", 3200],
    ["out", '<span class="m">  ⎿ </span><span class="g">214 passed</span>'],
    ["out", ""],
    ["out", '● Bash(nox msg reviewer "streaming is ready")'],
    ["mail", 1],
    ["wait", 600],
    ["out", ""],
    ["out", "● Done: 2 files changed, all tests pass."],
    ["agent", "idle"],
    ["out", ""],
    ["in", PS, "", "u"],
    ["wait", 7000],
    ["clear"],
  ],
  cargo: [
    ["wait", 7600],
    ["cmd", "cargo test -p nox_terminal"],
    ["out", '   <span class="g"><b>Compiling</b></span> nox_terminal v0.7.3'],
    ["wait", 1100],
    ["out", '    <span class="g"><b>Finished</b></span> `test` profile in 3.41s'],
    ["out", '     <span class="g"><b>Running</b></span> unittests src/lib.rs'],
    ["wait", 300],
    ["out", 'test parser::utf8_split_chunks ... <span class="g">ok</span>'],
    ["out", 'test pty::reads_in_chunks ... <span class="g">ok</span>'],
    ["out", 'test grid::scroll_region ... <span class="g">ok</span>'],
    ["out", ""],
    ["out", 'test result: <span class="g">ok</span>. 214 passed; 0 failed'],
    ["cmd", ""],
    ["wait", 9000],
    ["clear"],
  ],
  shell: [
    ["cmd", "nox wait backend"],
    ["wait", 12600],
    ["cmd", "nox inbox"],
    ["out", '<span class="y">[backend]</span> streaming is ready'],
    ["mail", 0],
    ["wait", 500],
    ["cmd", "git diff --stat"],
    ["out", ' pty.rs    | 59 <span class="g">++++++</span><span class="r">---</span>'],
    ["out", ' reader.rs | 22 <span class="g">++++</span><span class="r">-</span>'],
    ["cmd", ""],
    ["wait", 6000],
    ["clear"],
  ],
};

// Pause / resume: time only passes while the window is on screen and not paused.
let paused = false;
let onScreen = false;
const running = () => onScreen && !paused;
async function tick(ms) {
  let left = ms;
  do {
    while (!running()) await sleep(150);
    const step = Math.min(left, 100);
    await sleep(step);
    left -= step;
  } while (left > 0);
}

const animToggle = document.querySelector(".anim-toggle");
animToggle.addEventListener("click", () => {
  paused = !paused;
  term.classList.toggle("paused", paused);
  animToggle.setAttribute("aria-pressed", String(paused));
  animToggle.querySelector("span").textContent = paused ? "play animation" : "pause animation";
});

// All panes restart together, so the story stays in order on every loop.
let arrived = 0;
let release;
let gate = new Promise((r) => (release = r));
function loopBarrier() {
  const current = gate;
  if (++arrived === panes.length) {
    arrived = 0;
    release();
    gate = new Promise((r) => (release = r));
  }
  return current;
}

class Pane {
  constructor(el, script) {
    this.el = el;
    this.script = script;
  }

  line(html, cls) {
    const span = document.createElement("span");
    span.className = cls ? `l ${cls}` : "l";
    span.innerHTML = html;
    this.el.append(span);
    this.trim();
    return span;
  }

  // Like a terminal: text starts at the top and scrolls up once the pane is full.
  trim() {
    while (this.el.children.length > 1 && this.el.scrollHeight > this.el.clientHeight + 1) {
      this.el.firstChild.remove();
    }
  }

  cursorTo(span) {
    this.el.querySelector(".cur")?.remove();
    const cur = document.createElement("span");
    cur.className = "cur";
    span.append(cur);
  }

  async type(prefix, text, cls) {
    const span = this.line(prefix, cls);
    const node = document.createTextNode("");
    span.insertBefore(node, null);
    this.cursorTo(span);
    span.insertBefore(node, span.lastChild);
    if (!text) return;
    await tick(600);
    for (const ch of text) {
      node.data += ch;
      this.trim();
      await tick(30 + Math.random() * 60);
    }
    await tick(300);
  }

  async run() {
    for (;;) {
      for (const [op, a, b, c] of this.script) {
        await tick(0);
        if (op === "cmd") {
          if (this.el.children.length) this.line("");
          this.line(promptTop());
          await this.type(PS, a);
        } else if (op === "in") await this.type(a, b, c);
        else if (op === "out") {
          this.el.querySelector(".cur")?.remove();
          this.line(a);
        } else if (op === "wait") await tick(a);
        else if (op === "agent") setAgent(a);
        else if (op === "mail") mail.hidden = a === 0;
        else if (op === "clear") {
          await loopBarrier();
          this.el.replaceChildren();
          mail.hidden = true;
        }
      }
    }
  }

  // Reduced motion: the final frame, without the typing.
  renderStatic() {
    for (const [op, a, b, c] of this.script) {
      if (op === "cmd") {
        if (this.el.children.length) this.line("");
        this.line(promptTop());
        this.line(PS + a);
      } else if (op === "in") this.line(a + b, c);
      else if (op === "out") this.line(a);
      else if (op === "agent") setAgent(a);
      else if (op === "clear") break;
    }
  }
}

const panes = [...document.querySelectorAll("[data-script]")].map(
  (el) => new Pane(el, SCRIPTS[el.dataset.script]),
);
if (reducedMotion) {
  panes.forEach((p) => p.renderStatic());
  animToggle.hidden = true;
} else {
  const termObserver = new IntersectionObserver((entries) => {
    onScreen = entries[0].isIntersecting;
  });
  termObserver.observe(term);
  panes.forEach((p) => p.run());
}

// Demo videos: play in a modal. `data-video` lists YouTube ids and `data-video-times` their
// lengths; with more than one, a switch under the player picks between them. The YouTube embed
// (privacy-enhanced mode) is created on open and removed on close, so nothing loads from YouTube
// until asked and playback stops on close.
const videoModal = document.querySelector(".video-modal");
if (videoModal) {
  const frame = videoModal.querySelector(".video-frame");
  const bar = document.createElement("div");
  bar.className = "video-picks";
  bar.setAttribute("role", "group");
  bar.setAttribute("aria-label", "Videos");
  videoModal.append(bar);

  document.querySelectorAll("[data-video]").forEach((link) => {
    const ids = link.dataset.video.split(" ");
    const times = (link.dataset.videoTimes ?? "").split(" ");
    let picks = [];
    const play = (i) => {
      const iframe = document.createElement("iframe");
      iframe.src = `https://www.youtube-nocookie.com/embed/${ids[i]}?autoplay=1&rel=0&playsinline=1`;
      iframe.title = "nox demo video";
      iframe.allow = "autoplay; encrypted-media; picture-in-picture; fullscreen";
      iframe.referrerPolicy = "strict-origin-when-cross-origin";
      frame.replaceChildren(iframe);
      picks.forEach((b, j) => b.setAttribute("aria-pressed", String(i === j)));
    };
    link.addEventListener("click", (event) => {
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.button !== 0) return;
      event.preventDefault();
      picks = ids.length < 2 ? [] : ids.map((_, i) => {
        const b = document.createElement("button");
        b.type = "button";
        b.innerHTML = `Video ${i + 1}${times[i] ? `<span class="video-pick-time">${times[i]}</span>` : ""}`;
        b.addEventListener("click", () => play(i));
        return b;
      });
      bar.replaceChildren(...picks);
      bar.hidden = !picks.length;
      play(0);
      videoModal.showModal();
    });
  });

  videoModal.querySelector(".video-close").addEventListener("click", () => videoModal.close());
  // A click on the backdrop (the dialog itself, outside the frame) closes it.
  videoModal.addEventListener("click", (event) => {
    if (event.target === videoModal) videoModal.close();
  });
  videoModal.addEventListener("close", () => frame.replaceChildren());
}
