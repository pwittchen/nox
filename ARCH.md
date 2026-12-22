# nox — Architecture

How the code implements [SPEC.md](SPEC.md). The spec is the source of truth for behaviour; this
file explains where things live and the few places where the implementation differs.

## Overview

At runtime nox is one process, `nox-app`. GPUI owns the main thread; every pane's PTY has its own
I/O threads; agents running inside panes talk back to the app through the `nox` CLI over a
Unix control socket.

```
+---------------------------------- nox-app (one process) ---------------------------------+
|                                                                                          |
|  main thread: GPUI                                                                       |
|  +------------------------------------------------------------------------------------+  |
|  | Root  (root.rs, chrome.rs, root_actions.rs)                                        |  |
|  |   workspaces -> tabs -> split trees (nox_layout)    palette, dialogs, toasts       |  |
|  |                                                     Settings + About windows       |  |
|  |   +----------------------+  +----------------------+                               |  |
|  |   | Pane                 |  | Pane                 |  Coop per workspace (coop.rs):|  |
|  |   |  TerminalElement     |  |  TerminalElement     |  message bus, claims, waiters |  |
|  |   |  agent tracker       |  |  agent tracker       |                               |  |
|  |   +----------^-----------+  +----------^-----------+                ^              |  |
|  +--------------|-------------------------|----------------------------|--------------+  |
|                 | wakeups / events        |                            | requests        |
|  +--------------+-----------+  +----------+-----------+  +-------------+------------+    |
|  | Session  (nox_terminal)  |  | Session              |  | IPC server  (nox_ipc)    |    |
|  | reader / writer / waiter |  | ...                  |  | token auth, deferred     |    |
|  | / resize threads, Term   |  |                      |  | responders               |    |
|  +--------------+-----------+  +----------+-----------+  +-------------^------------+    |
|                 |                         |                            |                 |
|  config.toml <-> watcher (nox_config); session file (nox_layout)       |                 |
+-----------------|-------------------------|----------------------------|-----------------+
                  | PTY                     | PTY                        | Unix socket
           +------v------+          +-------v-------+                    |
           | zsh         |          | claude        |-- nox msg / wait --+
           |             |          | (an agent)    |   claim / status   (nox CLI, nox_cli;
           +-------------+          +---------------+                     also `nox mcp`)
```

Crates, top to bottom; arrows point at dependencies. Only `nox` and `nox_ui` use GPUI, and only
`nox_mac` touches AppKit (through objc2); the rest is plain Rust, tested without either.
`nox-app` also uses `nox_config`, `nox_theme`, `nox_terminal`, `nox_mac` and `nox_layout`
directly (setup, menus, the config watcher), left out of the drawing.

```
                nox-app  (crates/nox)                                         nox  (crates/nox_cli)
                    |                                                                     |
                    v                                                                     |
                 nox_ui   (GPUI)                                                          |
                    |                                                                     |
       +------------+-------------+------------+-----------+---------+-----------+        |
       v            v             v            v           v         v           v        |
 nox_terminal  nox_layout    nox_agents   nox_config   nox_theme  nox_mac     nox_ipc <---+
 PTY, Term     tabs, splits  agents, bus  config.toml  colors     objc2 glue  socket
```

## Crates

```
crates/
├── nox/            binary `nox-app`: app setup, menus, config watcher, global actions, the window
├── nox_cli/        binary `nox`: CLI for agents + `nox mcp` (MCP over stdio); depends on nox_ipc only
├── nox_terminal/   PTY session (reader / waiter / writer / resize threads), OSC sniffer, key and
│                   mouse encoders, resize coalescing, process inspection, shell integration,
│                   grapheme-aware input (emoji clusters)
├── nox_layout/     workspaces → tabs → split trees, geometry, navigation, session file (pure data)
├── nox_agents/     process icons + agent detection, agent state machine, message bus, claims,
│                   rate limiter, git HEAD / worktrees, project files + trust, hooks, resume plans,
│                   Claude Code skill / subagent discovery (`skills.rs`)
├── nox_ipc/        control-socket protocol, server (token auth, deferred responders), client
├── nox_config/     config model, lenient loading, comment-preserving writes, watcher, schema
├── nox_theme/      colors, theme files (bundled from themes/), contrast helpers, 256-color table
├── nox_mac/        objc2: NSMenu context menus, notifications, accessibility, Dock bounce, NSSound,
│                   IOPMAssertion, NSWindow background + window dragging, Option-key side
└── nox_ui/         GPUI views and elements (below)
```

Only `nox_ui` and `nox` depend on GPUI; everything else builds and tests without it.

### nox_ui

| File                  | What                                                                          |
|-----------------------|-------------------------------------------------------------------------------|
| `root.rs`             | `Root` entity: all workspaces, `PaneId → Entity<Pane>`, per-workspace `Coop` (bus, claims, activity), pane/tab/workspace operations, pane events |
| `chrome.rs`           | title bar, workspace chip, tab pills (top/bottom), sidebar, pane card, dividers |
| `detached.rs`         | tabs in their own window: `Root::detached`, detach / bring back, the `DetachedWindow` view, drag-out detection, the tab drag preview (a miniature from `terminal_element::mini_screen`, painted on a `canvas`) |
| `root_actions.rs`     | every app action handler + the palette pickers (commands, tabs, workspaces, agents, themes, appearance, send-to) |
| `pane.rs`             | `Pane` entity: session, title/cwd/icon/branch, status, agent tracker, keyboard/IME, mouse, selection, links, find, scrolling, header |
| `terminal_element.rs` | the grid as a custom `Element`: snapshot under a short lock, merged background quads, style runs snapped to the cell grid, cursor, selection, search, scrollbar |
| `sweep.rs`            | geometry of the copy / paste animations: the gradients to paint over the text at a given progress; pasted text is found on the screen by `nox_terminal::locate` |
| `coop.rs`             | control-socket bridge: IPC requests on the main thread; `wait` / `inbox --wait` / `claim --wait` / deferred `send` are held waiters, re-checked on state changes |
| `attention.rs`        | chime + notification rules (dedupe, once per pane until visited) |
| `persist.rs`          | session snapshot / restore, resume planning, resume sheet |
| `features.rs`         | open folder as workspace, project files + trust, worktrees, tab moves, hooks installer, CLI symlink |
| `palette.rs`, `dialog.rs`, `toast.rs`, `text_input.rs` | shared UI components |
| `settings.rs`         | the Settings window (a view over `config.toml`) |
| `config_io.rs`        | surgical writes + applying a new config live |
| `menus.rs`            | native context menus (tab, pane, workspace chip) |

#### Tests

`nox_ui` tests run on GPUI's headless test platform (`gpui` `test-support` dev-dependency,
`#[gpui::test]` with `TestAppContext`); a `Root` built in a test window spawns real panes.
`test_support.rs` installs the globals `main.rs` sets up (settings, theme, icons, input keys),
points `NOX_HOME` at a per-process temp dir and uses a plain `/bin/sh` (no `-l`, no rc files)
with IPC off. Test windows have no native handle, so `window_bg::apply` is a no-op under
`cfg(test)` and `window_bg::start_move` only counts window moves, and `menus.rs` hands context menus to the test instead of showing an `NSMenu`.
Tests that write the shared `config.toml` or `session.toml` take the lock in
`config_io::tests` / `persist::tests` (PTY creation is serialized by
`TerminalSession::spawn` itself, see below). What stays untested is native
glue (`nox_mac`, `nox/main.rs`) and paths the test platform leaves `unimplemented!` (file
pickers, character palette, minimize / zoom).

## Data flow

```
key ─▶ GPUI bindings (app actions) ─▶ else Pane::on_key_down ─▶ keys::encode ─▶ write(PTY)
       plain text ─▶ IME input handler (EntityInputHandler on Pane) ─▶ write(PTY)

PTY ─▶ reader thread: poll + read 64 KiB ─▶ OscSniffer (OSC 7/133/9/777, offsets)
                     ─▶ vte Processor under FairMutex, segment by segment (marks get the
                        cursor line at the exact point), into `GraphemeInput` (forwards every
                        Handler call to the Term, merges emoji clusters in `input`)
                     ─▶ one Wakeup if none pending
     ─▶ async channel ─▶ Pane::handle_event ─▶ cx.notify() ─▶ TerminalElement paints next frame
```

- Prompt marks (OSC 133) are recorded with the absolute line (`history_size + cursor line`) at
  the byte where the sequence ends; "Copy Last Output", `nox read --last-output` and ⌘↑/⌘↓ use
  them. Once scrollback is full the marks drift by the number of dropped lines (accepted).
- The child is reaped by a waiter thread (`waitpid`); if a background process keeps the PTY
  open, the exit is still reported after 300 ms.
- PTY creation + spawn is serialized by a process-wide lock in `TerminalSession::spawn` (macOS
  `openpty` uses the static `ptsname` buffer, and the master's `FD_CLOEXEC` is set after the
  fact, so concurrent spawns could fail or leak a master fd into another child).
- Dropping a session sends SIGHUP and hands the `Pty` to a reaper thread: alacritty's
  `Pty::drop` waits on the child without a timeout, so the reaper first escalates to SIGTERM /
  SIGKILL (0.5 s grace each, only while the child is unreaped) and drops the `Pty` after that.
- Agent background work (SPEC 7.12) is polled, not evented: each agent pane runs a 1 s timer
  (`Pane::poll_background`) while its agent is alive, which lists the foreground process's
  children (`proc_listchildpids` + `PROC_PIDTBSDINFO`, `process::detached_children`) only while
  the agent is idle. It is a pane flag shown as `TabStatus::Background`, not an `AgentState`, so
  the wire protocol, `nox wait` and attention are unchanged.
- PTY resizes go through `ResizeCoalescer` (≤ 1 per 33 ms, final one 50 ms after the last change)
  on a thread that is idle unless the size changes; `Term::resize` happens in the same frame.

## Concurrency rules in the UI

- A palette's item source must not read `Root` (palettes are created inside `Root` updates):
  pickers snapshot their items first.
- Native menus pop up from `dispatch_async` on the main queue, outside any GPUI callback; the
  chosen tag comes back through a channel to a foreground task.
- IPC requests are handled with `cx.spawn_in(window, …)` so handlers can spawn panes.
- Detached tabs (SPEC §6.8): `Root` keeps the state; a tab's window only reads `Root` in its
  render and changes it through the main window's handle (`main.update`), so every `Root`
  method still gets the main window (panes subscribe to it). Opening the window is deferred
  out of the `Root` update, because `open_window` renders at once. Layout operations take a tab
  and use `Root::tab_geom`: the detached window writes its layout area into a shared cell on
  every render. GPUI focus listeners are per window, so the detached window registers its
  panes' focus listeners there too (`Pane::watch_focus`). GPUI doesn't expose an active drag's
  payload: tab drags note their tab in a thread-local, and the root's `on_mouse_up_out` (a
  release outside the window, the drag still active) detaches it. GPUI draws a drag only inside
  its window, so past the edge `detached::drag_moved` (the root's `on_drag_move`, which keeps
  firing outside) shows the same preview entity in a `PopUp` window that follows the pointer.
  GPUI 0.2.2 can't move a window, so `window_bg::NativeView` moves it through `AppKit`; moves
  and the borderless / click-through restyle go through `nox_mac::dispatch_main`, because
  `AppKit` reports them to GPUI synchronously and GPUI can't take that while it handles the
  drag event (it logs "RefCell already borrowed").

## Build notes

- GPUI 0.2.2 from crates.io, pinned, with `runtime_shaders`: Metal shaders compile at runtime,
  so building doesn't need Xcode's separate Metal toolchain
  (`xcodebuild -downloadComponent MetalToolchain` enables precompiled shaders if wanted).
- `scripts/bundle.sh` builds `dist/nox.app`; `scripts/release/*` sign, notarize, build the dmg and
  appcast; the workflows in `.github/workflows` call them.
- The app icon lives in `Assets.xcassets` (transparent outside the rounded square;
  `scripts/icon_deborder.swift` removes a white rim from a new source image and scales the
  square to Apple's icon grid, 824 px with a 100 px margin on 1024, so it matches other Dock
  icons in size; regenerate the smaller sizes from its 1024 px output). The bundle script
  builds `nox.icns` from it. Only a bare / dev binary (no bundle identifier) sets it as the
  Dock icon at runtime: a runtime icon is a fixed image, so in `nox.app` the Dock uses
  `nox.icns`, which macOS restyles for the Dark / Clear / Tinted icon appearance.
- The app's name outside `dist/nox.app`: `crates/nox/build.rs` embeds a minimal `Info.plist`
  (`__TEXT,__info_plist`) so even a bare `cargo run` shows "nox" in the menu bar. The Dock
  still names a bare executable after its file (`nox-app`), so `scripts/run.sh` runs the debug
  build from a dev bundle, `target/debug/nox.app` (hard links to `nox-app` and the `nox` CLI,
  no bundle identifier, so it doesn't share defaults or notification permissions with the
  release app).
- The traffic lights: AppKit sizes them by the SDK recorded in the binary (from SDK 26 on, a
  14 pt frame with larger circles instead of a 16 pt frame with 12 pt circles), so a local build
  with a new Xcode looked different from a CI release. `crates/nox/build.rs` links `nox-app` with
  `-platform_version macos 11.0 15.5`, so every build gets the smaller lights, and
  `root::traffic_light_position` centres whatever frame AppKit reports
  (`nox_mac::traffic_light_height`) on the title bar, level with the tabs and buttons.
- A hidden title bar (`ui.title_bar = false`): `Root::layout_area` drops the bar's height and
  `chrome::render_root` draws the bar as an absolute, occluding overlay while
  `Root::titlebar_revealed` is set. That flag follows the pointer through window-level mouse
  listeners registered by a zero-size `canvas` (`chrome::titlebar_reveal_sensor`): an element
  listener wouldn't hear moves over the occluding bar, nor `MouseExitEvent` (the pointer leaving
  over the top edge). The traffic lights are hidden with `nox_mac::set_traffic_lights_hidden`.
- The cargo binary is `nox-app` (the CLI owns the name `nox` in `target/`), but both bundles
  install it as `Contents/MacOS/nox` (`CFBundleExecutable = nox`): fastfetch and similar tools
  name the terminal after the parent process's executable and would otherwise print
  `nox-app <version>`. The CLI lives in `Contents/Resources/bin/nox`, so the names don't clash.

## Differences from the spec

- **Iosevka is not bundled**: its four faces are ~45 MB and would break the `.dmg < 20 MB`
  target. It works when installed. The other ten families are bundled (`assets/fonts`).
- **Fonts load lazily** (`CTFontManager`-equivalent via GPUI's `add_fonts`): the configured
  terminal / interface fonts at startup, others when picked in Settings.
- **Unix socket length**: when `~/.nox/run/nox.sock` would exceed the 104-byte `sun_path` limit
  (e.g. a long `NOX_HOME`), nox uses `/tmp/nox-<uid>/nox.sock`; panes get the path in
  `NOX_SOCKET` either way.
- **PATH in panes**: rc files often reset `PATH`, so the shell-integration prompt hook re-adds
  `NOX_BIN_DIR` (the directory of the bundled `nox` CLI) when it's missing.
- **⌘+ / ⌘−** change the font size for the session (all panes, or the focused pane with
  `font.size_applies_to = "pane"`); ⌘0 resets to `font.size`. They don't write the config.
- **Agent hooks**: "Install Agent Hooks…" writes Claude Code hooks; Codex and Gemini CLI hook
  installers are not implemented yet.
- **Transparency** (SPEC §9): `window_bg::apply` switches the window between
  `WindowBackgroundAppearance::Opaque` and `Transparent` when it opens, on theme changes and on
  every `Settings` change; when transparent, `nox_mac::set_window_vibrancy` puts a native
  sidebar-material `NSVisualEffectView` (appearance from the theme's variant) under GPUI's
  drawing. Not GPUI's `Blurred`: its blur view strips the material's tint and saturation, which
  washed a dark theme out to grey over a light desktop. `window_bg::chrome_bg` gives the
  (alpha) chrome color, `chrome_theme` the theme with a stronger `text-muted`, and
  `inactive_text` the undimmed color of inactive sidebar rows (tab pills use the plain theme). Only the window root paints the chrome color (the title bar, sidebar and bottom bar paint none of their own), so
  the alpha never stacks; the pane card stays opaque.
- **Window dragging**: GPUI 0.2.2's `start_window_move` does nothing on macOS, and `AppKit`
  moves a transparent-titlebar window for any drag in the title-bar band, which swallowed tab
  drags. `window_bg::take_over_window_drag` switches the main window's content view to a runtime
  subclass whose `-mouseDownCanMoveWindow` returns `NO` (Settings and About keep the native
  behaviour); the empty title-bar space calls `window_bg::start_move`
  (`performWindowDragWithEvent:`), and interactive items stop the mouse-down.
- **Window close button** hides the app (`on_window_should_close` → `cx.hide()`, returning
  `false` so the window is never destroyed); `Application::on_reopen` reactivates the main window
  when the Dock icon is clicked. Only `⌘Q` / the menu / the Dock quit (`request_quit`).
- See [ROADMAP.md](ROADMAP.md) for features not implemented yet.
