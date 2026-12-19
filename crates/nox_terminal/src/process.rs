//! Foreground process inspection (SPEC §4.4, §4.6): `tcgetpgrp` on the PTY master, then
//! `proc_pidpath` / `proc_pidinfo` / `KERN_PROCARGS2` for the executable, arguments and cwd.
//! Cheap enough to run on prompt marks, focus changes and at most every 500 ms while output
//! flows.

use std::ffi::CStr;
use std::os::fd::RawFd;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForegroundProcess {
    pub pid: i32,
    /// Executable basename (`zsh`, `vim`, `node`).
    pub exe: String,
    /// Arguments without argv[0].
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
}

/// The foreground process group leader of the terminal behind `pty_fd`.
#[must_use]
pub fn foreground_pid(pty_fd: RawFd) -> Option<i32> {
    let pgrp = unsafe { libc::tcgetpgrp(pty_fd) };
    (pgrp > 0).then_some(pgrp)
}

#[must_use]
pub fn foreground_process(pty_fd: RawFd) -> Option<ForegroundProcess> {
    let pid = foreground_pid(pty_fd)?;
    process_info(pid)
}

#[must_use]
pub fn process_info(pid: i32) -> Option<ForegroundProcess> {
    let (launch_path, args) = match proc_args(pid) {
        Some((exe, args)) => (Some(exe), args),
        None => (None, vec![]),
    };
    let exe_path = proc_path(pid).or_else(|| launch_path.clone())?;
    let exe = resolve_program_name(&exe_path, launch_path.as_deref());
    // argv[0] of login shells is `-zsh`; normalize.
    let exe = exe.trim_start_matches('-').to_string();
    Some(ForegroundProcess { pid, exe, args, cwd: proc_cwd(pid) })
}

fn basename(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

/// `2.1.319`, `1.0.0-beta.2`: a file or directory named after a version.
fn is_version(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_digit())
        && name.contains('.')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_'))
}

/// `agent-host-2.0.25-macos-aarch64`: a name with a version part, typical of downloaded release
/// assets.
fn has_version_part(name: &str) -> bool {
    name.split(['-', '_']).any(is_version)
}

/// The program name of a process from its resolved executable path and the path it was launched
/// by (argv's exec path, before symlinks). Release-asset binaries reached through a symlink take
/// the symlink's name (Grok Build: `~/.local/bin/grok` → `agent-host-2.0.25-macos-aarch64` →
/// `grok`); everything else goes by [`program_name`].
fn resolve_program_name(exe_path: &str, launch_path: Option<&str>) -> String {
    let exe = program_name(exe_path);
    if has_version_part(&exe)
        && let Some(launch) = launch_path.map(basename)
        && !launch.is_empty()
        && !has_version_part(&launch)
    {
        return launch;
    }
    exe
}

/// The program name of an executable path: its basename, except for self-updating tools that
/// install versioned binaries (`~/.local/share/claude/versions/2.1.319` → `claude`), where it is
/// the nearest ancestor that isn't a version or a `versions` / `bin` directory.
fn program_name(path: &str) -> String {
    let base = basename(path);
    if !is_version(&base) {
        return base;
    }
    path.rsplit('/')
        .skip(1)
        .find(|c| !c.is_empty() && !is_version(c) && !matches!(*c, "versions" | "bin"))
        .map_or(base, str::to_string)
}

#[must_use]
pub fn proc_path(pid: i32) -> Option<String> {
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    if n <= 0 {
        return None;
    }
    buf.truncate(n as usize);
    String::from_utf8(buf).ok()
}

#[must_use]
pub fn proc_cwd(pid: i32) -> Option<PathBuf> {
    let mut info: libc::proc_vnodepathinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_vnodepathinfo>() as i32;
    let n = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDVNODEPATHINFO, 0, (&raw mut info).cast(), size) };
    if n != size {
        return None;
    }
    let raw = &info.pvi_cdir.vip_path;
    // `vip_path` is a fixed MAXPATHLEN buffer (declared as nested arrays in libc).
    let bytes: &[u8] = unsafe {
        std::slice::from_raw_parts(std::ptr::from_ref(raw).cast::<u8>(), std::mem::size_of_val(raw))
    };
    let cstr = CStr::from_bytes_until_nul(bytes).ok()?;
    let s = cstr.to_str().ok()?;
    (!s.is_empty()).then(|| PathBuf::from(s))
}

/// Executable path and arguments (without argv[0]) via `sysctl(KERN_PROCARGS2)`.
#[must_use]
pub fn proc_args(pid: i32) -> Option<(String, Vec<String>)> {
    let mut mib = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut size: libc::size_t = 0;
    let rc = unsafe {
        libc::sysctl(mib.as_mut_ptr(), 3, std::ptr::null_mut(), &raw mut size, std::ptr::null_mut(), 0)
    };
    if rc != 0 || size == 0 {
        return None;
    }
    let mut buf = vec![0u8; size];
    let rc = unsafe {
        libc::sysctl(mib.as_mut_ptr(), 3, buf.as_mut_ptr().cast(), &raw mut size, std::ptr::null_mut(), 0)
    };
    if rc != 0 {
        return None;
    }
    buf.truncate(size);
    parse_procargs2(&buf)
}

/// Layout: `argc: i32`, exec path, NULs, then argc NUL-terminated args, then env.
fn parse_procargs2(buf: &[u8]) -> Option<(String, Vec<String>)> {
    if buf.len() < 4 {
        return None;
    }
    let argc = i32::from_ne_bytes(buf[..4].try_into().ok()?) as usize;
    let mut rest = &buf[4..];
    let end = rest.iter().position(|&b| b == 0)?;
    let exe = String::from_utf8_lossy(&rest[..end]).into_owned();
    rest = &rest[end..];
    // Skip padding NULs.
    let start = rest.iter().position(|&b| b != 0)?;
    rest = &rest[start..];
    let mut args = Vec::with_capacity(argc);
    for _ in 0..argc {
        let end = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
        args.push(String::from_utf8_lossy(&rest[..end]).into_owned());
        rest = rest.get(end + 1..).unwrap_or(&[]);
    }
    if !args.is_empty() {
        args.remove(0);
    }
    Some((exe, args))
}

/// What [`detached_children`] needs to know about a process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProcBrief {
    pid: i32,
    pgid: i32,
    zombie: bool,
    /// Start time since the Unix epoch.
    started: Duration,
}

fn proc_brief(pid: i32) -> Option<ProcBrief> {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    let n = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), size) };
    if n != size {
        return None;
    }
    Some(ProcBrief {
        pid,
        pgid: info.pbi_pgid as i32,
        zombie: info.pbi_status == libc::SZOMB,
        started: Duration::new(info.pbi_start_tvsec, (info.pbi_start_tvusec * 1000) as u32),
    })
}

/// Direct children of `pid`.
fn child_pids(pid: i32) -> Vec<i32> {
    let mut buf = vec![0 as libc::pid_t; 1024];
    let bytes = (buf.len() * std::mem::size_of::<libc::pid_t>()) as i32;
    let n = unsafe { libc::proc_listchildpids(pid, buf.as_mut_ptr().cast(), bytes) };
    if n <= 0 {
        return Vec::new();
    }
    buf.truncate((n as usize).min(buf.len()));
    buf.retain(|&p| p > 0);
    buf
}

/// The children of `parent` (whose process group is `parent_pgid`) that count as detached work:
/// alive, in a process group of their own, and running for at least `min_age` at `now`.
fn detached_of(children: &[ProcBrief], parent_pgid: i32, now: Duration, min_age: Duration) -> Vec<i32> {
    children
        .iter()
        .filter(|c| !c.zombie && c.pgid != parent_pgid && now.saturating_sub(c.started) >= min_age)
        .map(|c| c.pid)
        .collect()
}

/// Children of `pid` that run in a process group of their own and have been alive for at least
/// `min_age` (SPEC 7.12 "background work"). Coding agents run their tool commands that way
/// (Claude Code puts each Bash command, `run_in_background` ones included, in a new session),
/// while helpers that live as long as the agent (MCP servers, `caffeinate`) stay in its group.
/// `min_age` filters out short-lived hook commands.
#[must_use]
pub fn detached_children(pid: i32, min_age: Duration) -> Vec<i32> {
    let Some(parent) = proc_brief(pid) else { return Vec::new() };
    let children: Vec<ProcBrief> = child_pids(pid).into_iter().filter_map(proc_brief).collect();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    detached_of(&children, parent.pgid, now, min_age)
}

/// The user's login shell: `$SHELL`, then the passwd entry, then `/bin/zsh`.
#[must_use]
pub fn login_shell() -> String {
    if let Ok(s) = std::env::var("SHELL")
        && !s.is_empty()
    {
        return s;
    }
    unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if !pw.is_null()
            && !(*pw).pw_shell.is_null()
            && let Ok(s) = CStr::from_ptr((*pw).pw_shell).to_str()
        {
            return s.to_string();
        }
    }
    "/bin/zsh".to_string()
}

/// `user@host` for titles (`pw@mbp`). Host is the short hostname.
#[must_use]
pub fn user_at_host() -> String {
    let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
    let mut buf = [0u8; 256];
    let host = unsafe {
        if libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) == 0 {
            CStr::from_bytes_until_nul(&buf).ok().and_then(|c| c.to_str().ok()).unwrap_or("localhost")
        } else {
            "localhost"
        }
    };
    let host = host.split('.').next().unwrap_or(host);
    format!("{user}@{host}")
}

/// `$HOME` shortened to `~`.
#[must_use]
pub fn tildify(path: &std::path::Path) -> String {
    if let Some(home) = dirs_home()
        && let Ok(rest) = path.strip_prefix(&home)
    {
        let rest = rest.to_string_lossy();
        return if rest.is_empty() { "~".into() } else { format!("~/{rest}") };
    }
    path.to_string_lossy().into_owned()
}

pub fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versioned_binaries_are_named_after_their_tool() {
        assert_eq!(program_name("/Users/pw/.local/share/claude/versions/2.1.319"), "claude");
        assert_eq!(program_name("/opt/tool/1.2.0/bin/1.2.0"), "tool");
        assert_eq!(program_name("/usr/bin/python3.12"), "python3.12");
        assert_eq!(program_name("/bin/zsh"), "zsh");
        assert_eq!(program_name("/x/v8"), "v8");
        assert_eq!(program_name("2.1.3"), "2.1.3");
    }

    #[test]
    fn release_assets_take_the_launch_name() {
        let grok = "/Users/pw/.grok/downloads/agent-host-2.0.25-macos-aarch64";
        assert_eq!(resolve_program_name(grok, Some("/Users/pw/.local/bin/grok")), "grok");
        assert_eq!(resolve_program_name(grok, Some(grok)), "agent-host-2.0.25-macos-aarch64");
        assert_eq!(resolve_program_name(grok, None), "agent-host-2.0.25-macos-aarch64");
        // Unversioned binaries keep their resolved name (`vi` → `vim`).
        assert_eq!(resolve_program_name("/usr/bin/vim", Some("/usr/bin/vi")), "vim");
        assert_eq!(resolve_program_name("/usr/bin/python3.12", Some("python3")), "python3.12");
        let claude = "/Users/pw/.local/share/claude/versions/2.1.319";
        assert_eq!(resolve_program_name(claude, Some("/Users/pw/.local/bin/claude")), "claude");
    }

    #[test]
    fn parses_procargs2() {
        let mut buf = 3i32.to_ne_bytes().to_vec();
        buf.extend(b"/usr/bin/node\0\0\0node\0/opt/claude/cli.js\0--resume\0HOME=/x\0");
        let (exe, args) = parse_procargs2(&buf).unwrap();
        assert_eq!(exe, "/usr/bin/node");
        assert_eq!(args, vec!["/opt/claude/cli.js", "--resume"]);
    }

    #[test]
    fn procargs2_edge_cases() {
        // Too short for argc.
        assert_eq!(parse_procargs2(&[1, 0]), None);
        // No NUL after the exec path.
        let mut buf = 1i32.to_ne_bytes().to_vec();
        buf.extend(b"/bin/sh");
        assert_eq!(parse_procargs2(&buf), None);
        // Only padding after the exec path.
        let mut buf = 1i32.to_ne_bytes().to_vec();
        buf.extend(b"/bin/sh\0\0\0");
        assert_eq!(parse_procargs2(&buf), None);
        // argc = 0: no arguments, but the exec path is still known.
        let mut buf = 0i32.to_ne_bytes().to_vec();
        buf.extend(b"/bin/sh\0\0HOME=/x\0");
        assert_eq!(parse_procargs2(&buf), Some(("/bin/sh".into(), vec![])));
        // argc larger than what's there: missing args come out empty, no panic.
        let mut buf = 3i32.to_ne_bytes().to_vec();
        buf.extend(b"/bin/sh\0sh\0-c");
        assert_eq!(parse_procargs2(&buf), Some(("/bin/sh".into(), vec!["-c".into(), String::new()])));
    }

    #[test]
    fn missing_process_and_fd() {
        // pid_max on macOS is 99999, so this pid can't exist.
        let pid = 999_999;
        assert_eq!(proc_path(pid), None);
        assert_eq!(proc_cwd(pid), None);
        assert_eq!(proc_args(pid), None);
        assert_eq!(process_info(pid), None);
        assert_eq!(foreground_pid(-1), None);
        assert_eq!(foreground_process(-1), None);
        assert_eq!(basename("/usr/bin/node"), "node");
        assert_eq!(basename("node"), "node");
    }

    #[test]
    fn own_process_args_and_path() {
        let pid = std::process::id() as i32;
        let path = proc_path(pid).unwrap();
        assert_eq!(std::path::Path::new(&path), std::env::current_exe().unwrap());
        let (_, args) = proc_args(pid).unwrap();
        let ours: Vec<String> = std::env::args().skip(1).collect();
        assert_eq!(args, ours);
    }

    #[test]
    fn detached_children_filter() {
        let brief = |pid, pgid, zombie, started| ProcBrief {
            pid,
            pgid,
            zombie,
            started: Duration::from_secs(started),
        };
        let children = [
            brief(11, 10, false, 0),  // in the parent's group (an MCP server)
            brief(12, 12, false, 0),  // own group: a background command
            brief(13, 13, true, 0),   // own group, but a zombie
            brief(14, 14, false, 99), // own group, too young
        ];
        let now = Duration::from_secs(100);
        assert_eq!(detached_of(&children, 10, now, Duration::from_secs(2)), vec![12]);
        assert_eq!(detached_of(&children, 10, now, Duration::ZERO), vec![12, 14]);
    }

    #[test]
    fn detached_children_of_this_process() {
        use std::os::unix::process::CommandExt;
        let me = std::process::id() as i32;
        let mut grouped = std::process::Command::new("/bin/sleep").arg("5").spawn().unwrap();
        let mut own = std::process::Command::new("/bin/sleep").arg("5").process_group(0).spawn().unwrap();
        let found = detached_children(me, Duration::ZERO);
        let (g, o) = (grouped.id() as i32, own.id() as i32);
        assert!(found.contains(&o), "{found:?} lacks {o}");
        assert!(!found.contains(&g), "{found:?} has {g}");
        assert!(!detached_children(me, Duration::from_secs(3600)).contains(&o));
        assert_eq!(detached_children(999_999, Duration::ZERO), Vec::<i32>::new());
        for c in [&mut grouped, &mut own] {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    #[test]
    fn login_shell_and_user_at_host() {
        let shell = login_shell();
        match std::env::var("SHELL") {
            Ok(s) if !s.is_empty() => assert_eq!(shell, s),
            _ => assert!(shell.starts_with('/'), "{shell}"),
        }
        let uh = user_at_host();
        let (user, host) = uh.split_once('@').unwrap();
        assert_eq!(user, std::env::var("USER").unwrap_or_else(|_| "user".into()));
        assert!(!host.is_empty() && !host.contains('.'), "{uh}");
    }

    #[test]
    fn own_process_info() {
        let pid = std::process::id() as i32;
        let info = process_info(pid).expect("info for self");
        assert!(!info.exe.is_empty());
        assert_eq!(info.cwd.as_deref(), std::env::current_dir().ok().as_deref());
    }

    #[test]
    fn tildify_home() {
        let home = dirs_home().unwrap();
        assert_eq!(tildify(&home), "~");
        assert_eq!(tildify(&home.join("x/y")), "~/x/y");
        assert_eq!(tildify(std::path::Path::new("/tmp")), "/tmp");
    }
}
