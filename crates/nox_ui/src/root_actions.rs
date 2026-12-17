//! Action handlers of the root view (SPEC §10): tabs, panes, workspaces, agents, palette and
//! pickers, view settings.

use std::fmt::Write as _;
use std::rc::Rc;

use gpui::{AppContext as _, Context, Div, Interactivity, Stateful, Window, prelude::*};
use nox_agents::AgentState;
use nox_layout::{Direction, SplitDirection};

use crate::actions::{
    ActivateLastTab, ActivateTab1, ActivateTab2, ActivateTab3, ActivateTab4, ActivateTab5, ActivateTab6,
    ActivateTab7, ActivateTab8, ActivateWorkspace1, ActivateWorkspace2, ActivateWorkspace3,
    ActivateWorkspace4, ActivateWorkspace5, ActivateWorkspace6, ActivateWorkspace7, ActivateWorkspace8,
    ActivateWorkspace9, AgentsPanel, BringTabBack, CloseOtherTabs, ClosePane, CloseTab, CloseWorkspace,
    CommandPalette, CopyMcpSetupCommand, DuplicateTab, EqualizePanes, FocusPaneDown, FocusPaneLeft,
    FocusPaneRight, FocusPaneUp, FontBigger, FontReset, FontSmaller, InstallAgentHooks,
    InstallCommandLineTool, LastWorkspace, Minimize, MoveTabLeft, MoveTabRight, MoveTabToNewWindow,
    NewAgentInWorktree, NewAgentTab, NewTab, NewWorkspace, NextAgent, NextPane, NextTab, NextWorkspace,
    OpenConfigFile, OpenFolderAsWorkspace, OpenSettings, PreviousPane, PreviousTab, PreviousWorkspace, Quit,
    RenamePane, RenameTab, RenameWorkspace, ResizePaneDown, ResizePaneLeft, ResizePaneRight, ResizePaneUp,
    ResumeAllAgents, SendSelectionTo, SendText, SetWorkspaceColor, Skills, SplitHorizontal, SplitVertical,
    Subagents, SwitchAppearance, SwitchTab, SwitchTheme, SwitchWorkspace, TabsPositionBottom,
    TabsPositionLeft, TabsPositionTop, ToggleFullScreen, ToggleMaximizePane, ToggleSidebar, Zoom,
};
use crate::palette::{Palette, PaletteItem, PaletteOptions, Source};
use crate::pane::{PaneSpawn, Startup};
use crate::root::{LayoutOp, RenameTarget, Root};
use crate::settings_state::Settings;
use crate::theme::Theme;

macro_rules! on {
    ($el:expr, $cx:expr, $action:ty, $body:expr) => {
        $el.on_action($cx.listener(
            move |this: &mut Root, _: &$action, window: &mut Window, cx: &mut Context<Root>| {
                #[allow(clippy::redundant_closure_call)]
                ($body)(this, window, cx)
            },
        ))
    };
}

pub fn register(el: Stateful<Div>, cx: &mut Context<Root>) -> Stateful<Div> {
    let el = on!(el, cx, NewTab, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| r.new_tab(w, cx));
    let el = on!(el, cx, ClosePane, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        if let Some(p) = r.focused_pane_id() {
            r.request_close_pane(p, w, cx);
        }
    });
    let el = on!(el, cx, CloseTab, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        let a = r.ws.active;
        if let Some(t) = r.active_tab().map(|t| t.id) {
            r.request_close_tab(a, t, w, cx);
        }
    });
    let el = on!(el, cx, ActivateTab1, |r: &mut Root, w: &mut Window, cx| r.activate_tab(0, w, cx));
    let el = on!(el, cx, ActivateTab2, |r: &mut Root, w: &mut Window, cx| r.activate_tab(1, w, cx));
    let el = on!(el, cx, ActivateTab3, |r: &mut Root, w: &mut Window, cx| r.activate_tab(2, w, cx));
    let el = on!(el, cx, ActivateTab4, |r: &mut Root, w: &mut Window, cx| r.activate_tab(3, w, cx));
    let el = on!(el, cx, ActivateTab5, |r: &mut Root, w: &mut Window, cx| r.activate_tab(4, w, cx));
    let el = on!(el, cx, ActivateTab6, |r: &mut Root, w: &mut Window, cx| r.activate_tab(5, w, cx));
    let el = on!(el, cx, ActivateTab7, |r: &mut Root, w: &mut Window, cx| r.activate_tab(6, w, cx));
    let el = on!(el, cx, ActivateTab8, |r: &mut Root, w: &mut Window, cx| r.activate_tab(7, w, cx));
    let el = on!(el, cx, ActivateLastTab, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        if r.ws.active_mut().select_last() {
            r.after_tab_switch(w, cx);
        }
    });
    let el = on!(el, cx, PreviousTab, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        r.ws.active_mut().prev_tab();
        r.after_tab_switch(w, cx);
    });
    let el = on!(el, cx, NextTab, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        r.ws.active_mut().next_tab();
        r.after_tab_switch(w, cx);
    });
    let el = on!(el, cx, MoveTabLeft, |r: &mut Root, _w: &mut Window, cx: &mut Context<Root>| {
        r.ws.active_mut().move_tab_left();
        r.session_changed(cx);
        cx.notify();
    });
    let el = on!(el, cx, MoveTabRight, |r: &mut Root, _w: &mut Window, cx: &mut Context<Root>| {
        r.ws.active_mut().move_tab_right();
        r.session_changed(cx);
        cx.notify();
    });
    let el = on!(el, cx, RenameTab, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        if let Some(t) = r.active_tab().map(|t| t.id) {
            r.start_rename(RenameTarget::Tab(t), w, cx);
        }
    });
    let el = on!(el, cx, RenamePane, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        if let Some(p) = r.focused_pane_id() {
            r.start_rename(RenameTarget::Pane(p), w, cx);
        }
    });
    let el = on!(el, cx, DuplicateTab, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        let a = r.ws.active;
        if let Some(t) = r.active_tab().map(|t| t.id) {
            r.duplicate_tab(a, t, w, cx);
        }
    });
    let el = on!(el, cx, CloseOtherTabs, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        let a = r.ws.active;
        if let Some(t) = r.active_tab().map(|t| t.id) {
            r.close_other_tabs(a, t, w, cx);
        }
    });
    let el = on!(el, cx, SplitVertical, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        r.split(SplitDirection::Vertical, None, w, cx);
    });
    let el = on!(el, cx, SplitHorizontal, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        r.split(SplitDirection::Horizontal, None, w, cx);
    });
    let el =
        on!(el, cx, FocusPaneLeft, |r: &mut Root, w, cx| main_op(r, LayoutOp::Focus(Direction::Left), w, cx));
    let el = on!(el, cx, FocusPaneRight, |r: &mut Root, w, cx| main_op(
        r,
        LayoutOp::Focus(Direction::Right),
        w,
        cx
    ));
    let el =
        on!(el, cx, FocusPaneUp, |r: &mut Root, w, cx| main_op(r, LayoutOp::Focus(Direction::Up), w, cx));
    let el =
        on!(el, cx, FocusPaneDown, |r: &mut Root, w, cx| main_op(r, LayoutOp::Focus(Direction::Down), w, cx));
    let el = on!(el, cx, PreviousPane, |r: &mut Root, w, cx| main_op(r, LayoutOp::Previous, w, cx));
    let el = on!(el, cx, NextPane, |r: &mut Root, w, cx| main_op(r, LayoutOp::Next, w, cx));
    let el = on!(el, cx, ResizePaneLeft, |r: &mut Root, w, cx| main_op(
        r,
        LayoutOp::Resize(Direction::Left),
        w,
        cx
    ));
    let el = on!(el, cx, ResizePaneRight, |r: &mut Root, w, cx| main_op(
        r,
        LayoutOp::Resize(Direction::Right),
        w,
        cx
    ));
    let el =
        on!(el, cx, ResizePaneUp, |r: &mut Root, w, cx| main_op(r, LayoutOp::Resize(Direction::Up), w, cx));
    let el = on!(el, cx, ResizePaneDown, |r: &mut Root, w, cx| main_op(
        r,
        LayoutOp::Resize(Direction::Down),
        w,
        cx
    ));
    let el = on!(el, cx, EqualizePanes, |r: &mut Root, w, cx| main_op(r, LayoutOp::Equalize, w, cx));
    let el =
        on!(el, cx, ToggleMaximizePane, |r: &mut Root, w, cx| main_op(r, LayoutOp::ToggleMaximize, w, cx));
    let el = on!(el, cx, MoveTabToNewWindow, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        if let Some(t) = r.active_tab().map(|t| t.id) {
            r.detach_tab(t, None, w, cx);
        }
    });
    let el = on!(el, cx, BringTabBack, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        if let Some(t) = r.active_tab().map(|t| t.id) {
            r.bring_back(t, w, cx);
        }
    });

    // Workspaces.
    let el = on!(el, cx, NewWorkspace, |r: &mut Root, w: &mut Window, cx| r.new_workspace_sheet(w, cx));
    let el = on!(el, cx, OpenFolderAsWorkspace, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        let force = w.modifiers().alt;
        r.prompt_open_folder(force, w, cx);
    });
    let el =
        on!(el, cx, SwitchWorkspace, |r: &mut Root, w: &mut Window, cx| open_workspace_switcher(r, w, cx));
    let el = on!(el, cx, ActivateWorkspace1, |r: &mut Root, w: &mut Window, cx| r.switch_workspace(0, w, cx));
    let el = on!(el, cx, ActivateWorkspace2, |r: &mut Root, w: &mut Window, cx| r.switch_workspace(1, w, cx));
    let el = on!(el, cx, ActivateWorkspace3, |r: &mut Root, w: &mut Window, cx| r.switch_workspace(2, w, cx));
    let el = on!(el, cx, ActivateWorkspace4, |r: &mut Root, w: &mut Window, cx| r.switch_workspace(3, w, cx));
    let el = on!(el, cx, ActivateWorkspace5, |r: &mut Root, w: &mut Window, cx| r.switch_workspace(4, w, cx));
    let el = on!(el, cx, ActivateWorkspace6, |r: &mut Root, w: &mut Window, cx| r.switch_workspace(5, w, cx));
    let el = on!(el, cx, ActivateWorkspace7, |r: &mut Root, w: &mut Window, cx| r.switch_workspace(6, w, cx));
    let el = on!(el, cx, ActivateWorkspace8, |r: &mut Root, w: &mut Window, cx| r.switch_workspace(7, w, cx));
    let el = on!(el, cx, ActivateWorkspace9, |r: &mut Root, w: &mut Window, cx| r.switch_workspace(8, w, cx));
    let el = on!(el, cx, PreviousWorkspace, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        r.ws.prev();
        let a = r.ws.active;
        r.switch_workspace(a, w, cx);
    });
    let el = on!(el, cx, NextWorkspace, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        r.ws.next();
        let a = r.ws.active;
        r.switch_workspace(a, w, cx);
    });
    let el = on!(el, cx, LastWorkspace, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        if r.ws.toggle_last() {
            let a = r.ws.active;
            r.switch_workspace(a, w, cx);
        }
    });
    let el = on!(el, cx, CloseWorkspace, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        let a = r.ws.active;
        r.request_close_workspace(a, w, cx);
    });
    let el = on!(el, cx, RenameWorkspace, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        let id = r.ws.active().id;
        r.start_rename(RenameTarget::Workspace(id), w, cx);
    });
    let el = on!(el, cx, SetWorkspaceColor, |r: &mut Root, w: &mut Window, cx| open_color_picker(r, w, cx));

    // Agents.
    let el = on!(el, cx, NewAgentTab, |r: &mut Root, w: &mut Window, cx| open_agent_picker(r, w, cx));
    let el =
        on!(el, cx, NewAgentInWorktree, |r: &mut Root, w: &mut Window, cx| r.new_agent_in_worktree(w, cx));
    let el = on!(el, cx, AgentsPanel, |r: &mut Root, w: &mut Window, cx| open_agents_panel(r, w, cx));
    let el = on!(el, cx, NextAgent, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        let waiting = r.waiting_agents(cx);
        if waiting.is_empty() {
            crate::toast::show(cx, "No agent is waiting for you.");
            return;
        }
        // Cycle: skip agents already visited in this round.
        r.next_agent_cursor.retain(|p| waiting.contains(p));
        let next = waiting.iter().find(|p| !r.next_agent_cursor.contains(p)).copied().unwrap_or_else(|| {
            r.next_agent_cursor.clear();
            waiting[0]
        });
        r.next_agent_cursor.push(next);
        r.reveal_pane(next, w, cx);
    });
    let el = on!(el, cx, SendSelectionTo, |r: &mut Root, w: &mut Window, cx| open_send_to(r, w, cx));
    let el = on!(el, cx, InstallAgentHooks, |_r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        crate::features::install_agent_hooks(w, cx);
    });
    let el =
        on!(el, cx, CopyMcpSetupCommand, |r: &mut Root, w: &mut Window, cx| crate::features::copy_mcp_setup(
            r, w, cx
        ));
    let el = on!(el, cx, Skills, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        let kind = nox_agents::skills::Kind::Skill;
        crate::features::open_skills(r, kind, &nox_agents::skills::global_dir(kind), None, w, cx);
    });
    let el = on!(el, cx, Subagents, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        let kind = nox_agents::skills::Kind::Subagent;
        crate::features::open_skills(r, kind, &nox_agents::skills::global_dir(kind), None, w, cx);
    });
    let el = on!(el, cx, ResumeAllAgents, |r: &mut Root, w: &mut Window, cx| r.resume_all_agents(w, cx));
    let el = on!(el, cx, InstallCommandLineTool, |_r: &mut Root, w: &mut Window, cx: &mut Context<Root>| {
        crate::features::install_cli(w, cx);
    });

    // View.
    let el = on!(el, cx, CommandPalette, |r: &mut Root, w: &mut Window, cx| open_command_palette(r, w, cx));
    let el = on!(el, cx, SwitchTab, |r: &mut Root, w: &mut Window, cx| open_tab_switcher(r, w, cx));
    let el = on!(el, cx, ToggleSidebar, |_r: &mut Root, _w: &mut Window, cx: &mut Context<Root>| {
        let t = &Settings::global(cx).config.tabs;
        // Left mode hides / shows the sidebar; top / bottom mode swaps the tab bar for it.
        if t.position == nox_config::TabsPosition::Left {
            let v = !t.sidebar_visible;
            crate::config_io::set_value(cx, "tabs.sidebar_visible", v);
        } else {
            let v = !t.sidebar_replaces_tabs;
            crate::config_io::set_value(cx, "tabs.sidebar_replaces_tabs", v);
        }
    });
    let el = on!(el, cx, FontBigger, |r: &mut Root, w: &mut Window, cx| font_step(r, 1.0, w, cx));
    let el = on!(el, cx, FontSmaller, |r: &mut Root, w: &mut Window, cx| font_step(r, -1.0, w, cx));
    let el = on!(el, cx, FontReset, |r: &mut Root, w: &mut Window, cx| font_step(r, 0.0, w, cx));
    let el = on!(el, cx, SwitchTheme, |r: &mut Root, w: &mut Window, cx| open_theme_picker(r, w, cx));
    let el =
        on!(el, cx, SwitchAppearance, |r: &mut Root, w: &mut Window, cx| open_appearance_picker(r, w, cx));
    let el = on!(el, cx, TabsPositionTop, |_r: &mut Root, _w: &mut Window, cx: &mut Context<Root>| {
        crate::config_io::set_value(cx, "tabs.position", "top");
    });
    let el = on!(el, cx, TabsPositionBottom, |_r: &mut Root, _w: &mut Window, cx: &mut Context<Root>| {
        crate::config_io::set_value(cx, "tabs.position", "bottom");
    });
    let el = on!(el, cx, TabsPositionLeft, |_r: &mut Root, _w: &mut Window, cx: &mut Context<Root>| {
        crate::config_io::set_value(cx, "tabs.position", "left");
    });
    let el = on!(el, cx, OpenSettings, |_r: &mut Root, _w: &mut Window, cx: &mut Context<Root>| {
        crate::settings::open_settings_window(cx);
    });
    let el =
        on!(el, cx, OpenConfigFile, |r: &mut Root, w: &mut Window, cx| crate::features::open_config_file(
            r, w, cx
        ));
    let el = on!(el, cx, ToggleFullScreen, |_r: &mut Root, w: &mut Window, _cx: &mut Context<Root>| w
        .toggle_fullscreen());
    let el =
        on!(el, cx, Minimize, |_r: &mut Root, w: &mut Window, _cx: &mut Context<Root>| w.minimize_window());
    let el = on!(el, cx, Zoom, |_r: &mut Root, w: &mut Window, _cx: &mut Context<Root>| w.zoom_window());
    let el = on!(el, cx, SendText, |_r: &mut Root, _w: &mut Window, _cx: &mut Context<Root>| {});
    on!(el, cx, Quit, |r: &mut Root, w: &mut Window, cx: &mut Context<Root>| request_quit(r, w, cx))
}

/// A layout change to the main window's active tab (none when that tab is detached).
fn main_op(r: &mut Root, op: LayoutOp, w: &mut Window, cx: &mut Context<Root>) {
    if let Some(t) = r.main_tab_id() {
        r.layout_op(t, op, w, cx);
    }
}

fn font_step(r: &mut Root, delta: f32, _w: &mut Window, cx: &mut Context<Root>) {
    let settings = Settings::global(cx);
    let base = settings.term_font.size;
    let per_pane = settings.config.font.size_applies_to == nox_config::SizeAppliesTo::Pane;
    if per_pane {
        if let Some(p) = r.focused_pane() {
            p.update(cx, |p, cx| {
                let cur = p.font_size_override.unwrap_or(base);
                p.font_size_override = if delta == 0.0 { None } else { Some((cur + delta).clamp(6.0, 72.0)) };
                cx.notify();
            });
        }
    } else {
        let cur = r.font_override.unwrap_or(base);
        r.font_override = if delta == 0.0 { None } else { Some((cur + delta).clamp(6.0, 72.0)) };
        let f = r.font_override;
        for p in r.panes.values() {
            p.update(cx, |p, cx| {
                p.font_size_override = f;
                cx.notify();
            });
        }
    }
    cx.notify();
}

/// Quit nox (`⌘Q`, menu, Dock): asks first when processes or agents
/// are running (`app.confirm_close`), otherwise when `app.confirm_quit` is on (SPEC §6.4).
pub fn request_quit(r: &mut Root, w: &mut Window, cx: &mut Context<Root>) {
    quit_with(r, w, cx, true);
}

/// Quit to install an update: only running processes / agents ask first (the user already chose
/// "Install and Relaunch").
pub fn request_quit_for_update(r: &mut Root, w: &mut Window, cx: &mut Context<Root>) {
    quit_with(r, w, cx, false);
}

fn quit_with(r: &mut Root, w: &mut Window, cx: &mut Context<Root>, ask_always: bool) {
    let busy: Vec<String> = r
        .panes
        .values()
        .filter(|p| p.read(cx).is_busy() && !p.read(cx).is_agent())
        .filter_map(|p| p.read(cx).process_display_name())
        .collect();
    let agents = r.panes.values().filter(|p| p.read(cx).agent_state() == Some(AgentState::Working)).count();
    if (!busy.is_empty() || agents > 0) && Settings::global(cx).config.app.confirm_close {
        let mut msg = String::new();
        if !busy.is_empty() {
            let _ = write!(msg, "Still running: {}. ", busy.join(", "));
        }
        if agents > 0 {
            let _ = write!(msg, "{agents} agent(s) are working; they'll be resumed next time.");
        }
        let this = cx.entity().downgrade();
        crate::dialog::confirm(w, cx, "Quit nox?", msg, "Quit", move |_, cx| {
            let _ = this.update(cx, |r, cx| {
                r.save_session_now(cx);
                cx.quit();
            });
        });
        return;
    }
    let app = &Settings::global(cx).config.app;
    if ask_always && app.confirm_quit {
        let msg = if app.restore_session {
            "Your workspaces, tabs and panes will be restored next time."
        } else {
            "All workspaces, tabs and panes will be closed."
        };
        let this = cx.entity().downgrade();
        crate::dialog::confirm(w, cx, "Quit nox?", msg, "Quit", move |_, cx| {
            let _ = this.update(cx, |r, cx| {
                r.save_session_now(cx);
                cx.quit();
            });
        });
        return;
    }
    r.save_session_now(cx);
    cx.quit();
}

// ---- palettes --------------------------------------------------------------------------------

fn shortcut_hint(action: &dyn gpui::Action, w: &Window) -> Option<String> {
    let binding = w.bindings_for_action(action).into_iter().last()?;
    Some(
        binding
            .keystrokes()
            .iter()
            .map(|k| crate::util_keys::pretty_keystroke(k.inner()))
            .collect::<Vec<_>>()
            .join(" "),
    )
}

fn open_command_palette(r: &mut Root, w: &mut Window, cx: &mut Context<Root>) {
    // Snapshot shortcut hints now (needs the window's keymap).
    let commands: Vec<(String, Box<dyn gpui::Action>, Option<String>)> = crate::actions::palette_commands()
        .into_iter()
        .map(|(label, a)| {
            let hint = shortcut_hint(a.as_ref(), w);
            (label.to_string(), a, hint)
        })
        .collect();
    let commands = Rc::new(commands);
    let source: Source = Rc::new(move |_, _| {
        commands
            .iter()
            .map(|(label, action, hint)| {
                let a = action.boxed_clone();
                let mut it = PaletteItem::new(label.clone())
                    .on_select(move |window, cx| window.dispatch_action(a.boxed_clone(), cx));
                if let Some(h) = hint {
                    it = it.hint(h.clone());
                }
                it
            })
            .collect()
    });
    let palette = cx.new(|cx| Palette::new(source, PaletteOptions::default(), w, cx));
    r.open_palette(palette, w, cx);
}

fn open_tab_switcher(r: &mut Root, w: &mut Window, cx: &mut Context<Root>) {
    let this = cx.entity().downgrade();
    let mut items = Vec::new();
    let theme = Theme::global(cx).clone();
    for (wi, ws) in r.ws.list.iter().enumerate() {
        for (ti, t) in ws.tabs.iter().enumerate() {
            let title = r.tab_title(t, ti, cx);
            let cwd = r.panes.get(&t.focused).map(|p| p.read(cx).cwd_display()).unwrap_or_default();
            let icon =
                r.panes.get(&t.focused).map_or(nox_agents::Icon::TERMINAL, |p| p.read(cx).icon.clone());
            let pane = t.focused;
            let this = this.clone();
            items.push(
                PaletteItem::new(title)
                    .detail(format!("{} · {cwd}", ws.name))
                    .icon(
                        crate::icons::icon_path(&icon),
                        Some(crate::icons::icon_color(&icon, theme.text_muted)),
                    )
                    .dot(crate::chrome::status_dot(&theme, r.tab_status(t, cx)))
                    .keywords(ws.name.clone())
                    .on_select(move |window, cx| {
                        let _ = this.update(cx, |r, cx| r.reveal_pane(pane, window, cx));
                    }),
            );
            let _ = wi;
        }
    }
    let items = Rc::new(items);
    let source: Source = Rc::new(move |_, _| (*items).clone());
    let palette = cx.new(|cx| {
        Palette::new(
            source,
            PaletteOptions { placeholder: "Switch to tab…".into(), ..Default::default() },
            w,
            cx,
        )
    });
    r.open_palette(palette, w, cx);
}

fn open_workspace_switcher(r: &mut Root, w: &mut Window, cx: &mut Context<Root>) {
    let this = cx.entity().downgrade();
    let theme = Theme::global(cx).clone();
    let mut items = Vec::new();
    // Once any workspace has a color, every row gets a swatch (muted when unset) next to its
    // status dot, so the color stays visible while agents run.
    let any_color = r.ws.list.iter().any(|ws| ws.color.as_deref().and_then(|c| theme.named(c)).is_some());
    for (i, ws) in r.ws.list.iter().enumerate() {
        let mut counts = [0usize; 4];
        for t in &ws.tabs {
            for p in t.panes() {
                let Some(e) = r.panes.get(&p).map(|e| e.read(cx)) else { continue };
                match e.agent_state() {
                    Some(AgentState::NeedsInput) => counts[0] += 1,
                    Some(AgentState::Working) => counts[1] += 1,
                    Some(AgentState::Idle) if e.agent_in_background() => counts[3] += 1,
                    Some(AgentState::Idle) => counts[2] += 1,
                    _ => {}
                }
            }
        }
        let mut hint = Vec::new();
        if counts[0] > 0 {
            hint.push(format!("{} needs input", counts[0]));
        }
        if counts[1] > 0 {
            hint.push(format!("{} working", counts[1]));
        }
        if counts[3] > 0 {
            hint.push(format!("{} in background", counts[3]));
        }
        if counts[2] > 0 {
            hint.push(format!("{} idle", counts[2]));
        }
        let root_dir = ws.root.as_ref().map_or_else(
            || if ws.root_missing { "root missing".into() } else { "no root".into() },
            |p| nox_terminal::process::tildify(p),
        );
        let muted = theme.text_muted.opacity(0.4);
        let color = ws.color.as_deref().and_then(|c| theme.named(c));
        let status = crate::chrome::status_dot(&theme, r.workspace_status(ws, cx));
        let (swatch, dot) =
            if any_color { (Some(color.unwrap_or(muted)), status) } else { (None, status.or(Some(muted))) };
        let this = this.clone();
        items.push(
            PaletteItem::new(ws.name.clone())
                .detail(root_dir)
                .hint(if hint.is_empty() { format!("⌃⌘{}", i + 1) } else { hint.join(" · ") })
                .swatch(swatch)
                .dot(dot)
                .on_select(move |window, cx| {
                    let _ = this.update(cx, |r, cx| r.switch_workspace(i, window, cx));
                }),
        );
    }
    let this2 = cx.entity().downgrade();
    items.push(PaletteItem::new("New Workspace…").on_select(move |window, cx| {
        let _ = this2.update(cx, |r, cx| r.new_workspace_sheet(window, cx));
    }));
    let items = Rc::new(items);
    let source: Source = Rc::new(move |_, _| (*items).clone());
    let active = r.ws.active;
    let palette = cx.new(|cx| {
        Palette::new(
            source,
            PaletteOptions {
                placeholder: "Switch workspace…".into(),
                preselect: Some(active),
                ..Default::default()
            },
            w,
            cx,
        )
    });
    r.open_palette(palette, w, cx);
}

fn open_color_picker(r: &mut Root, w: &mut Window, cx: &mut Context<Root>) {
    let this = cx.entity().downgrade();
    let idx = r.ws.active;
    let source: Source = Rc::new(move |_, cx| {
        let theme = Theme::global(cx).clone();
        let mut v = vec![{
            let this = this.clone();
            PaletteItem::new("None").on_select(move |_, cx| {
                let _ = this.update(cx, |r, cx| {
                    r.ws.list[idx].color = None;
                    r.session_changed(cx);
                    cx.notify();
                });
            })
        }];
        for name in nox_theme::ANSI_NAMES.iter().take(8).skip(1) {
            let this = this.clone();
            let n = name.to_string();
            v.push(PaletteItem::new(*name).dot(theme.named(name)).on_select(move |_, cx| {
                let n = n.clone();
                let _ = this.update(cx, |r, cx| {
                    r.ws.list[idx].color = Some(n);
                    r.session_changed(cx);
                    cx.notify();
                });
            }));
        }
        v
    });
    let palette = cx.new(|cx| {
        Palette::new(
            source,
            PaletteOptions { placeholder: "Workspace color…".into(), ..Default::default() },
            w,
            cx,
        )
    });
    r.open_palette(palette, w, cx);
}

fn open_agent_picker(r: &mut Root, w: &mut Window, cx: &mut Context<Root>) {
    let this = cx.entity().downgrade();
    let defs: Vec<(String, String)> =
        Settings::global(cx).config.agents.defs.iter().map(|(k, d)| (k.clone(), d.command.clone())).collect();
    let ws = r.ws.active;
    let source: Source = Rc::new(move |_, cx| {
        let theme = Theme::global(cx).clone();
        let reg = cx.global::<crate::icons::IconRegistry>();
        defs.iter()
            .map(|(k, cmd)| {
                let icon = reg.table.icon_for_kind(k);
                let this = this.clone();
                let k2 = k.clone();
                PaletteItem::new(k.clone())
                    .detail(cmd.clone())
                    .icon(crate::icons::icon_path(&icon), Some(crate::icons::icon_color(&icon, theme.text)))
                    .on_select(move |window, cx| {
                        let _ = this.update(cx, |r, cx| r.launch_agent(ws, &k2, None, window, cx));
                    })
            })
            .collect()
    });
    let palette = cx.new(|cx| {
        Palette::new(
            source,
            PaletteOptions { placeholder: "New agent tab…".into(), ..Default::default() },
            w,
            cx,
        )
    });
    r.open_palette(palette, w, cx);
}

fn open_send_to(r: &mut Root, w: &mut Window, cx: &mut Context<Root>) {
    let Some(src) = r.focused_pane() else { return };
    let text = {
        let p = src.read(cx);
        p.session
            .as_ref()
            .and_then(|s| s.term().lock().selection_to_string().filter(|t| !t.trim().is_empty()))
            .or_else(|| p.session.as_ref().and_then(nox_terminal::TerminalSession::last_output))
    };
    let Some(text) = text else {
        crate::toast::show(cx, "Nothing to send: no selection and no last command output.");
        return;
    };
    let src_id = r.focused_pane_id();
    let ws = r.ws.active().id;
    let this = cx.entity().downgrade();
    let theme = Theme::global(cx).clone();
    let mut panes: Vec<(bool, nox_layout::PaneId, String, String, nox_agents::Icon)> = Vec::new();
    if let Some(i) = r.ws.index_of(ws) {
        for (ti, t) in r.ws.list[i].tabs.iter().enumerate() {
            for p in t.panes() {
                if Some(p) == src_id {
                    continue;
                }
                let Some(e) = r.panes.get(&p) else { continue };
                let e = e.read(cx);
                panes.push((e.is_agent(), p, r.pane_name(p, cx), r.tab_title(t, ti, cx), e.icon.clone()));
            }
        }
    }
    panes.sort_by_key(|(agent, ..)| !*agent);
    let text = Rc::new(text);
    let items: Vec<PaletteItem> = panes
        .into_iter()
        .map(|(agent, p, name, tab, icon)| {
            let this = this.clone();
            let text = text.clone();
            PaletteItem::new(name)
                .detail(tab)
                .hint(if agent { "agent" } else { "" })
                .icon(crate::icons::icon_path(&icon), Some(crate::icons::icon_color(&icon, theme.text_muted)))
                .on_select(move |window, cx| {
                    let text = text.clone();
                    let _ = this.update(cx, |r, cx| {
                        if let Some(e) = r.panes.get(&p).cloned() {
                            e.update(cx, |e, _| {
                                if let Some(s) = &e.session {
                                    s.paste_bracketed(&text, false);
                                }
                            });
                        }
                        r.reveal_pane(p, window, cx);
                    });
                })
        })
        .collect();
    let items = Rc::new(items);
    let source: Source = Rc::new(move |_, _| (*items).clone());
    let palette = cx.new(|cx| {
        Palette::new(
            source,
            PaletteOptions {
                placeholder: "Send selection to…".into(),
                keep_order: true,
                ..Default::default()
            },
            w,
            cx,
        )
    });
    r.open_palette(palette, w, cx);
}

fn open_agents_panel(r: &mut Root, w: &mut Window, cx: &mut Context<Root>) {
    // Build both lists now: the palette's source must not read `Root` while it is updating.
    let lists = Rc::new([agents_items(r, cx), activity_items(r)]);
    let source: Source = Rc::new(move |tab, _| lists[tab.min(1)].clone());
    let palette = cx.new(|cx| {
        Palette::new(
            source,
            PaletteOptions {
                placeholder: "Agents…".into(),
                tabs: vec!["Agents".into(), "Activity".into()],
                keep_order: true,
                footer: "↑↓ navigate   ↵ jump   ⇥ activity   esc close".into(),
                ..Default::default()
            },
            w,
            cx,
        )
    });
    r.open_palette(palette, w, cx);
}

/// The Activity log of the active workspace, newest first.
fn activity_items(root: &Root) -> Vec<PaletteItem> {
    let ws = root.ws.active().id;
    let Some(coop) = root.coop.get(&ws) else { return vec![] };
    let items: Vec<PaletteItem> = coop
        .activity
        .newest_first()
        .map(|e| {
            let ago = e.ts.elapsed().map(crate::util::short_duration).unwrap_or_default();
            PaletteItem::new(format!("{} · {:?}", e.source_name, e.kind))
                .detail(e.detail.clone())
                .hint(format!("{ago} ago"))
        })
        .collect();
    if items.is_empty() {
        return vec![PaletteItem::header("No messages, sends, spawns or claims yet in this workspace.")];
    }
    items
}

/// Every agent of every workspace, grouped by workspace: needs input first, then idle-unseen,
/// then working (SPEC §7.12).
fn agents_items(root: &Root, cx: &mut Context<Root>) -> Vec<PaletteItem> {
    let this = cx.entity().downgrade();
    let theme = Theme::global(cx).clone();
    let mut groups: Vec<PaletteItem> = Vec::new();
    for w in &root.ws.list {
        let mut rows: Vec<(u8, PaletteItem)> = Vec::new();
        for (ti, t) in w.tabs.iter().enumerate() {
            for p in t.panes() {
                let Some(e) = root.panes.get(&p) else { continue };
                let e = e.read(cx);
                let Some(a) = &e.agent else { continue };
                if a.tracker.state() == AgentState::Exited {
                    continue;
                }
                let dur = crate::util::short_duration(a.tracker.since().elapsed());
                let (rank, state) = match a.tracker.state() {
                    AgentState::NeedsInput => (0, format!("needs input · {dur}")),
                    AgentState::Idle if e.done_unseen => (1, "idle · unseen".to_string()),
                    AgentState::Working => (2, format!("working · {dur}")),
                    AgentState::Idle if e.agent_in_background() => (3, "idle · background".to_string()),
                    _ => (4, "idle".to_string()),
                };
                let mut detail = vec![root.tab_title(t, ti, cx)];
                if let Some(m) = a.tracker.message() {
                    detail.push(m.to_string());
                }
                detail.push(e.cwd_display());
                if let Some(b) = &e.branch {
                    detail.push(format!("⎇ {b}"));
                }
                if e.unread > 0 {
                    detail.push(format!("✉ {}", e.unread));
                }
                if !e.claims.is_empty() {
                    detail.push(format!("{} claim(s)", e.claims.len()));
                }
                let color = match a.tracker.state() {
                    AgentState::NeedsInput => Some(theme.ansi(4)),
                    AgentState::Working => Some(theme.ansi(3)),
                    AgentState::Idle if e.agent_in_background() => {
                        Some(crate::pane::background_color(&theme))
                    }
                    _ => None,
                };
                let this2 = this.clone();
                rows.push((
                    rank,
                    PaletteItem::new(root.pane_name(p, cx))
                        .detail(detail.join(" · "))
                        .hint(state)
                        .dot(color)
                        .icon(
                            crate::icons::icon_path(&e.icon),
                            Some(crate::icons::icon_color(&e.icon, theme.text_muted)),
                        )
                        .keywords(w.name.clone())
                        .on_select(move |window, cx| {
                            let _ = this2.update(cx, |r, cx| r.reveal_pane(p, window, cx));
                        }),
                ));
            }
        }
        if rows.is_empty() {
            continue;
        }
        rows.sort_by_key(|(r, _)| *r);
        groups.push(PaletteItem::header(w.name.clone()));
        groups.extend(rows.into_iter().map(|(_, i)| i));
    }
    if groups.is_empty() {
        groups.push(PaletteItem::header("No agents are running. ⌥⌘T starts one."));
    }
    groups
}

fn open_theme_picker(r: &mut Root, w: &mut Window, cx: &mut Context<Root>) {
    let original = cx.global::<crate::theme::ThemeState>().clone();
    let names = nox_theme::available_theme_names(&nox_config::themes_dir());
    let current = original.file.name.clone();
    let preselect = names.iter().position(|n| *n == current);
    let this = cx.entity().downgrade();
    let orig2 = original.clone();
    let this_cancel = this.clone();
    let source: Source = Rc::new(move |_, _| {
        names
            .iter()
            .map(|name| {
                let (n1, n2) = (name.clone(), name.clone());
                let this = this.clone();
                let this2 = this.clone();
                let mode = orig2.mode;
                PaletteItem::new(name.clone())
                    .on_highlight(move |window, cx| {
                        let (file, _) = crate::theme::load_theme_file(&n1);
                        let state = crate::theme::ThemeState { file, mode, notices: vec![] };
                        cx.set_global(state.clone());
                        let appearance = window.appearance();
                        crate::theme::apply(cx, &state, appearance);
                        let _ = this.update(cx, |r, cx| r.on_theme_changed(window, cx));
                    })
                    .on_select(move |window, cx| {
                        crate::config_io::set_value(cx, "ui.theme", n2.as_str());
                        let _ = this2.update(cx, |r, cx| r.on_theme_changed(window, cx));
                    })
            })
            .collect()
    });
    let on_cancel: crate::palette::Action = Rc::new(move |window, cx| {
        cx.set_global(original.clone());
        let appearance = window.appearance();
        crate::theme::apply(cx, &original, appearance);
        let _ = this_cancel.update(cx, |r, cx| r.on_theme_changed(window, cx));
    });
    let palette = cx.new(|cx| {
        Palette::new(
            source,
            PaletteOptions {
                placeholder: "Switch theme…".into(),
                on_cancel: Some(on_cancel),
                keep_order: true,
                preselect,
                footer: "↑↓ preview   ↵ apply   esc restore".into(),
                ..Default::default()
            },
            w,
            cx,
        )
    });
    r.open_palette(palette, w, cx);
}

fn open_appearance_picker(r: &mut Root, w: &mut Window, cx: &mut Context<Root>) {
    let original = cx.global::<crate::theme::ThemeState>().clone();
    if original.file.is_single_variant() {
        crate::toast::show(
            cx,
            format!("“{}” has a single variant; appearance can't change.", original.file.name),
        );
        return;
    }
    let this = cx.entity().downgrade();
    let this_cancel = this.clone();
    let orig2 = original.clone();
    let modes = [
        ("System", nox_config::Mode::System, "system"),
        ("Light", nox_config::Mode::Light, "light"),
        ("Dark", nox_config::Mode::Dark, "dark"),
    ];
    let preselect = modes.iter().position(|(_, m, _)| *m == original.mode);
    let source: Source = Rc::new(move |_, _| {
        modes
            .iter()
            .map(|(label, mode, key)| {
                let (mode, key) = (*mode, *key);
                let this = this.clone();
                let this2 = this.clone();
                let base = orig2.clone();
                PaletteItem::new(*label)
                    .on_highlight(move |window, cx| {
                        let state = crate::theme::ThemeState { mode, ..base.clone() };
                        cx.set_global(state.clone());
                        let appearance = window.appearance();
                        crate::theme::apply(cx, &state, appearance);
                        let _ = this.update(cx, |r, cx| r.on_theme_changed(window, cx));
                    })
                    .on_select(move |window, cx| {
                        crate::config_io::set_value(cx, "ui.mode", key);
                        let _ = this2.update(cx, |r, cx| r.on_theme_changed(window, cx));
                    })
            })
            .collect()
    });
    let on_cancel: crate::palette::Action = Rc::new(move |window, cx| {
        cx.set_global(original.clone());
        let appearance = window.appearance();
        crate::theme::apply(cx, &original, appearance);
        let _ = this_cancel.update(cx, |r, cx| r.on_theme_changed(window, cx));
    });
    let palette = cx.new(|cx| {
        Palette::new(
            source,
            PaletteOptions {
                placeholder: "Switch appearance…".into(),
                on_cancel: Some(on_cancel),
                keep_order: true,
                preselect,
                footer: "↑↓ preview   ↵ apply   esc restore".into(),
                ..Default::default()
            },
            w,
            cx,
        )
    });
    r.open_palette(palette, w, cx);
}

#[allow(dead_code)]
fn _unused(_: PaneSpawn, _: Startup, _: Interactivity) {}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::actions as a;
    use crate::root::tests::{detach_session, dialog_title, make_agent, open, quiet_config, shell_config};
    use gpui::{Entity, TestAppContext, VisualTestContext};
    use nox_layout::PaneId;

    fn tab_ids(root: &Entity<Root>, cx: &mut VisualTestContext) -> Vec<nox_layout::TabId> {
        root.read_with(cx, |r, _| r.ws.active().tabs.iter().map(|t| t.id).collect())
    }

    fn active_tab(root: &Entity<Root>, cx: &mut VisualTestContext) -> usize {
        root.read_with(cx, |r, _| r.ws.active().active_tab)
    }

    fn focused(root: &Entity<Root>, cx: &mut VisualTestContext) -> PaneId {
        root.read_with(cx, |r, _| r.focused_pane_id().unwrap())
    }

    fn has_palette(root: &Entity<Root>, cx: &mut VisualTestContext) -> bool {
        root.read_with(cx, |r, _| r.palette.is_some())
    }

    #[gpui::test]
    fn tab_navigation_and_reordering(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        cx.dispatch_action(a::NewTab);
        cx.dispatch_action(a::NewTab);
        let ids = tab_ids(&root, cx);
        cx.dispatch_action(a::ActivateTab1);
        assert_eq!(active_tab(&root, cx), 0);
        cx.dispatch_action(a::ActivateTab3);
        assert_eq!(active_tab(&root, cx), 2);
        cx.dispatch_action(a::ActivateTab2);
        assert_eq!(active_tab(&root, cx), 1);
        cx.dispatch_action(a::ActivateLastTab);
        assert_eq!(active_tab(&root, cx), 2);
        cx.dispatch_action(a::NextTab);
        assert_eq!(active_tab(&root, cx), 0, "wraps around");
        cx.dispatch_action(a::PreviousTab);
        assert_eq!(active_tab(&root, cx), 2);
        // Unused slots do nothing.
        for act in [
            Box::new(a::ActivateTab4) as Box<dyn gpui::Action>,
            Box::new(a::ActivateTab5),
            Box::new(a::ActivateTab6),
            Box::new(a::ActivateTab7),
            Box::new(a::ActivateTab8),
        ] {
            cx.update(|w, cx| w.dispatch_action(act, cx));
            cx.run_until_parked();
        }
        assert_eq!(active_tab(&root, cx), 2);
        cx.dispatch_action(a::MoveTabLeft);
        assert_eq!(tab_ids(&root, cx), vec![ids[0], ids[2], ids[1]]);
        assert_eq!(active_tab(&root, cx), 1);
        cx.dispatch_action(a::MoveTabRight);
        assert_eq!(tab_ids(&root, cx), ids);
        // Missing workspaces are ignored.
        for act in [
            Box::new(a::ActivateWorkspace1) as Box<dyn gpui::Action>,
            Box::new(a::ActivateWorkspace3),
            Box::new(a::ActivateWorkspace4),
            Box::new(a::ActivateWorkspace5),
            Box::new(a::ActivateWorkspace6),
            Box::new(a::ActivateWorkspace7),
            Box::new(a::ActivateWorkspace8),
            Box::new(a::ActivateWorkspace9),
        ] {
            cx.update(|w, cx| w.dispatch_action(act, cx));
            cx.run_until_parked();
        }
        root.read_with(cx, |r, _| assert_eq!(r.ws.active, 0));
        cx.dispatch_action(a::SendText(String::new()));
    }

    #[gpui::test]
    fn focus_resize_and_equalize_panes(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        let left = focused(&root, cx);
        cx.dispatch_action(a::SplitVertical);
        let right = focused(&root, cx);
        cx.dispatch_action(a::FocusPaneLeft);
        assert_eq!(focused(&root, cx), left);
        cx.dispatch_action(a::FocusPaneRight);
        assert_eq!(focused(&root, cx), right);
        cx.dispatch_action(a::SplitHorizontal);
        let bottom = focused(&root, cx);
        cx.dispatch_action(a::FocusPaneUp);
        assert_eq!(focused(&root, cx), right);
        cx.dispatch_action(a::FocusPaneDown);
        assert_eq!(focused(&root, cx), bottom);

        let rects = |root: &Entity<Root>, cx: &mut VisualTestContext| {
            root.update_in(cx, |r, w, cx| {
                let area = r.layout_area(w, cx);
                let t = r.active_tab().unwrap();
                t.layout.layout_rects(area, crate::root::DIVIDER_PX)
            })
        };
        let before = rects(&root, cx);
        let w_of =
            |rs: &Vec<(PaneId, nox_layout::Rect)>, p: PaneId| rs.iter().find(|(q, _)| *q == p).unwrap().1;
        cx.dispatch_action(a::ResizePaneLeft);
        let after = rects(&root, cx);
        assert!(w_of(&after, bottom).w > w_of(&before, bottom).w, "grows to the left");
        cx.dispatch_action(a::ResizePaneRight);
        cx.dispatch_action(a::ResizePaneUp);
        let up = rects(&root, cx);
        assert!(w_of(&up, bottom).h > w_of(&before, bottom).h);
        cx.dispatch_action(a::ResizePaneDown);
        cx.dispatch_action(a::ResizePaneLeft);
        cx.dispatch_action(a::EqualizePanes);
        let eq = rects(&root, cx);
        assert!((w_of(&eq, left).w - w_of(&eq, right).w).abs() <= 1.0);
    }

    #[gpui::test]
    fn command_palette_runs_the_chosen_command(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        cx.dispatch_action(a::CommandPalette);
        assert!(has_palette(&root, cx));
        cx.simulate_input("New Tab");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        root.read_with(cx, |r, _| {
            assert!(r.palette.is_none());
            assert_eq!(r.ws.active().tabs.len(), 2);
        });
        cx.dispatch_action(a::CommandPalette);
        cx.simulate_keystrokes("escape");
        assert!(!has_palette(&root, cx));
        assert_eq!(root.read_with(cx, |r, _| r.ws.active().tabs.len()), 2);
    }

    #[gpui::test]
    fn tab_switcher_reveals_tabs_across_workspaces(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        let target = root.update_in(cx, |r, w, cx| {
            let idx = r.create_workspace(Some("other".into()), None, w, cx);
            let p = r.add_tab(idx, crate::pane::PaneSpawn::default(), w, cx);
            r.ws.list[idx].tabs[0].custom_name = Some("zebra".into());
            r.switch_workspace(0, w, cx);
            p
        });
        cx.dispatch_action(a::SwitchTab);
        assert!(has_palette(&root, cx));
        cx.simulate_input("zebra");
        cx.simulate_keystrokes("enter");
        root.read_with(cx, |r, _| {
            assert_eq!(r.ws.active, 1);
            assert_eq!(r.focused_pane_id(), Some(target));
        });
    }

    #[gpui::test]
    fn workspace_switcher_switches_and_offers_new(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        root.update_in(cx, |r, w, cx| {
            let idx = r.create_workspace(Some("gamma".into()), None, w, cx);
            r.add_tab(idx, crate::pane::PaneSpawn::default(), w, cx);
            r.ws.list[idx].color = Some("red".into());
            r.ws.list[idx].root_missing = true;
            r.switch_workspace(0, w, cx);
        });
        let p = root.read_with(cx, |r, _| r.ws.list[1].tabs[0].focused);
        make_agent(&root, p, "fake", AgentState::Working, cx);
        cx.dispatch_action(a::SwitchWorkspace);
        cx.simulate_input("gamma");
        cx.simulate_keystrokes("enter");
        root.read_with(cx, |r, _| assert_eq!(r.ws.active, 1));
        cx.dispatch_action(a::SwitchWorkspace);
        cx.simulate_input("New Workspace");
        cx.simulate_keystrokes("enter");
        assert_eq!(dialog_title(cx).as_deref(), Some("New Workspace"));
        cx.simulate_keystrokes("escape");
    }

    #[gpui::test]
    fn color_picker_sets_and_clears_the_workspace_color(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        cx.dispatch_action(a::SetWorkspaceColor);
        cx.simulate_input("red");
        cx.simulate_keystrokes("enter");
        root.read_with(cx, |r, _| assert_eq!(r.ws.active().color.as_deref(), Some("red")));
        cx.dispatch_action(a::SetWorkspaceColor);
        cx.simulate_input("None");
        cx.simulate_keystrokes("enter");
        root.read_with(cx, |r, _| assert_eq!(r.ws.active().color, None));
    }

    #[gpui::test]
    fn agent_picker_launches_the_chosen_agent(cx: &mut TestAppContext) {
        let mut cfg = quiet_config();
        cfg.agents.defs.clear();
        cfg.agents
            .defs
            .insert("fake".into(), nox_config::AgentDef { command: "true".into(), ..Default::default() });
        let (root, cx) = open(cx, cfg);
        cx.dispatch_action(a::NewAgentTab);
        cx.simulate_input("fake");
        cx.simulate_keystrokes("enter");
        root.read_with(cx, |r, cx| {
            assert_eq!(r.ws.active().tabs.len(), 2);
            let p = r.focused_pane().unwrap();
            assert_eq!(p.read(cx).agent.as_ref().map(|a| a.kind.as_str()), Some("fake"));
        });
    }

    #[gpui::test]
    fn next_agent_cycles_through_waiting_agents(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        // None waiting: stays put.
        let start = focused(&root, cx);
        cx.dispatch_action(a::NextAgent);
        assert_eq!(focused(&root, cx), start);
        let (x, y) = root.update_in(cx, |r, w, cx| {
            let x = r.split(SplitDirection::Vertical, None, w, cx).unwrap();
            let idx = r.create_workspace(Some("b".into()), None, w, cx);
            let y = r.add_tab(idx, crate::pane::PaneSpawn::default(), w, cx);
            r.switch_workspace(0, w, cx);
            (x, y)
        });
        make_agent(&root, x, "fake", AgentState::NeedsInput, cx);
        make_agent(&root, y, "fake", AgentState::NeedsInput, cx);
        cx.dispatch_action(a::NextAgent);
        let first = focused(&root, cx);
        cx.dispatch_action(a::NextAgent);
        let second = focused(&root, cx);
        assert_ne!(first, second);
        let mut both = vec![first, second];
        both.sort();
        let mut want = vec![x, y];
        want.sort();
        assert_eq!(both, want);
        // A new round starts over.
        cx.dispatch_action(a::NextAgent);
        assert_eq!(focused(&root, cx), first);
    }

    #[gpui::test]
    fn agents_panel_groups_agents_by_workspace(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        let empty = root.update(cx, |r, cx| (agents_items(r, cx), activity_items(r)));
        assert_eq!(empty.0.len(), 1);
        assert!(empty.0[0].header);
        assert!(empty.0[0].label.contains("No agents"));
        assert!(empty.1[0].header);
        let (p0, p1, p2) = root.update_in(cx, |r, w, cx| {
            let p0 = r.focused_pane_id().unwrap();
            let p1 = r.split(SplitDirection::Vertical, None, w, cx).unwrap();
            let idx = r.create_workspace(Some("second".into()), None, w, cx);
            let p2 = r.add_tab(idx, crate::pane::PaneSpawn::default(), w, cx);
            r.switch_workspace(0, w, cx);
            (p0, p1, p2)
        });
        make_agent(&root, p0, "claude", AgentState::Working, cx);
        make_agent(&root, p1, "codex", AgentState::NeedsInput, cx);
        make_agent(&root, p2, "claude", AgentState::Idle, cx);
        root.update(cx, |r, cx| {
            r.panes[&p2].update(cx, |p, _| {
                p.done_unseen = true;
                p.unread = 2;
                p.claims = vec!["src".into()];
                p.branch = Some("main".into());
            });
        });
        let items = root.update(cx, |r, cx| agents_items(r, cx));
        let labels: Vec<(bool, String)> = items.iter().map(|i| (i.header, i.label.to_string())).collect();
        let ws0 = root.read_with(cx, |r, _| r.ws.list[0].name.clone());
        assert_eq!(
            labels,
            vec![
                (true, ws0),
                (false, "codex".into()),
                (false, "claude".into()),
                (true, "second".into()),
                (false, "claude".into()),
            ]
        );
        assert!(items[1].hint.as_ref().unwrap().starts_with("needs input"));
        assert!(items[2].hint.as_ref().unwrap().starts_with("working"));
        assert_eq!(items[4].hint.as_ref().map(ToString::to_string).as_deref(), Some("idle · unseen"));
        let detail = items[4].detail.as_ref().unwrap();
        assert!(detail.contains("claude msg") && detail.contains("⎇ main"));
        assert!(detail.contains("✉ 2") && detail.contains("1 claim(s)"));

        // The panel itself; Tab shows the activity list; ↵ jumps to the agent. (A query with a
        // `-`: the random scratch-dir names in the details can't match it.)
        root.update(cx, |r, cx| r.panes[&p2].update(cx, |p, _| p.custom_name = Some("zz-target".into())));
        cx.dispatch_action(a::AgentsPanel);
        assert!(has_palette(&root, cx));
        cx.simulate_keystrokes("tab");
        cx.simulate_keystrokes("shift-tab");
        cx.simulate_input("zz-target");
        cx.simulate_keystrokes("enter");
        root.read_with(cx, |r, _| {
            assert_eq!(r.ws.active, 1);
            assert_eq!(r.focused_pane_id(), Some(p2));
        });
    }

    #[gpui::test]
    fn send_selection_without_output_opens_nothing(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        let p = focused(&root, cx);
        detach_session(&root, p, cx);
        cx.dispatch_action(a::SplitVertical);
        cx.dispatch_action(a::FocusPaneLeft);
        cx.dispatch_action(a::SendSelectionTo);
        assert!(!has_palette(&root, cx));
    }

    #[gpui::test]
    fn theme_picker_previews_and_restores_on_escape(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        let name = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| cx.global::<crate::theme::ThemeState>().file.name.clone())
        };
        let original = name(cx);
        cx.dispatch_action(a::SwitchTheme);
        assert!(has_palette(&root, cx));
        cx.simulate_keystrokes("down");
        assert_ne!(name(cx), original, "highlight previews the next theme");
        cx.simulate_keystrokes("escape");
        assert_eq!(name(cx), original);
        assert!(!has_palette(&root, cx));

        let mode =
            |cx: &mut VisualTestContext| cx.update(|_, cx| cx.global::<crate::theme::ThemeState>().mode);
        let m0 = mode(cx);
        cx.dispatch_action(a::SwitchAppearance);
        if has_palette(&root, cx) {
            cx.simulate_keystrokes("down");
            cx.simulate_keystrokes("escape");
            assert_eq!(mode(cx), m0);
        }
    }

    #[gpui::test]
    fn per_pane_font_size(cx: &mut TestAppContext) {
        let mut cfg = quiet_config();
        cfg.font.size_applies_to = nox_config::SizeAppliesTo::Pane;
        let (root, cx) = open(cx, cfg);
        let a0 = focused(&root, cx);
        cx.dispatch_action(a::SplitVertical);
        let b = focused(&root, cx);
        let base = cx.update(|_, cx| Settings::global(cx).term_font.size);
        cx.dispatch_action(a::FontBigger);
        root.read_with(cx, |r, cx| {
            assert_eq!(r.font_override, None);
            assert_eq!(r.panes[&b].read(cx).font_size_override, Some(base + 1.));
            assert_eq!(r.panes[&a0].read(cx).font_size_override, None);
        });
        cx.dispatch_action(a::FontReset);
        root.read_with(cx, |r, cx| assert_eq!(r.panes[&b].read(cx).font_size_override, None));
    }

    #[gpui::test]
    fn quitting_saves_nothing_after_quit_started(cx: &mut TestAppContext) {
        let mut c = quiet_config();
        c.app.confirm_quit = false;
        let (root, cx) = open(cx, c);
        root.update(cx, |r, _| r.quitting = true);
        cx.dispatch_action(a::Quit);
        assert_eq!(dialog_title(cx), None, "nothing runs, confirm_quit off: no confirmation");
    }

    #[gpui::test]
    fn confirm_quit_asks_even_when_idle(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, quiet_config());
        root.update(cx, |r, _| r.quitting = true);
        cx.dispatch_action(a::Quit);
        assert_eq!(dialog_title(cx).as_deref(), Some("Quit nox?"));
    }

    /// Run `sleep` in the focused pane's shell and wait (bounded) until it is in the foreground.
    fn make_busy(root: &Entity<Root>, cx: &mut VisualTestContext) -> bool {
        let p = root.read_with(cx, |r, _| r.focused_pane().unwrap());
        cx.update(|_, cx| p.update(cx, |p, _| p.write(b"sleep 5\r")));
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            cx.run_until_parked();
            if cx.update(|_, cx| p.read(cx).is_busy()) {
                // Pick up the foreground process now (normally a throttled refresh does).
                cx.update(|_, cx| p.update(cx, crate::pane::Pane::refresh_info));
                return cx.update(|_, cx| p.read(cx).process_display_name()).is_some();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[gpui::test]
    fn busy_panes_ask_before_closing(cx: &mut TestAppContext) {
        let (root, cx) = open(cx, shell_config());
        cx.dispatch_action(a::SplitVertical);
        assert!(make_busy(&root, cx), "sleep reached the foreground");
        let busy = focused(&root, cx);
        for (act, title) in [
            (Box::new(a::ClosePane) as Box<dyn gpui::Action>, "Close this pane?"),
            (Box::new(a::CloseTab), "Close this tab?"),
            (Box::new(a::Quit), "Quit nox?"),
        ] {
            cx.update(|w, cx| w.dispatch_action(act, cx));
            cx.run_until_parked();
            assert_eq!(dialog_title(cx).as_deref(), Some(title));
            cx.simulate_keystrokes("escape");
            assert_eq!(dialog_title(cx), None);
        }
        let ws = root.read_with(cx, |r, _| r.ws.active().name.clone());
        cx.dispatch_action(a::CloseWorkspace);
        assert_eq!(dialog_title(cx), Some(format!("Close workspace “{ws}”?")));
        cx.simulate_keystrokes("escape");
        assert!(root.read_with(cx, |r, _| r.panes.contains_key(&busy)));
        // Confirming closes it.
        cx.dispatch_action(a::ClosePane);
        cx.simulate_keystrokes("enter");
        root.read_with(cx, |r, _| {
            assert!(!r.panes.contains_key(&busy));
            assert_eq!(r.active_tab().unwrap().panes().len(), 1);
        });
    }
}
