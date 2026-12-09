#!/usr/bin/env python3
"""PreToolUse hook for Bash: keep AI agents away from the nox the user runs.

The user often runs the agent that develops nox inside the installed release app, so driving that
app (keystrokes, clicks, AppleScript, launching or killing it, or the `nox` CLI over the inherited
NOX_SOCKET) breaks their session. UI / integration testing goes through scripts/dev_drive.sh,
which launches the debug build with a scratch NOX_HOME and sends input only to that PID.

Exit 2 with a reason on stderr blocks the command; exit 0 lets it run.
"""

import json
import re
import sys

USE = "Use scripts/dev_drive.sh (debug build, scratch NOX_HOME, PID-checked input) instead."

# Where a command word starts: line start or after `;`, `&`, `|`, `(`, `$(`, a backquote, or
# `env` / `sudo` / `exec`. Keeps prose (heredocs, commit messages) mentioning `open` from matching.
CMD = r"(?:^|[;&|(`]|\$\()\s*(?:(?:env|sudo|exec|command)\s+(?:-\S+\s+|\w+=\S*\s+)*)?"

RULES = [
    (
        CMD + r"\S*/Applications/nox\.app/Contents/(MacOS|Resources/bin)/",
        "runs a binary of the installed release app.",
        False,
    ),
    (
        CMD + r"open\b[^|;&\n]*(nox\.app\b|-a\s*['\"]?nox\b|-b\s*['\"]?com\.pwittchen\.nox)",
        "opens a nox app bundle by name / path / bundle id, which can start or focus the release app.",
        False,
    ),
    (
        r"application\s+(id\s+)?\\?['\"](nox|nox-app|com\.pwittchen\.nox)\\?['\"]",
        "targets nox by name / bundle id in AppleScript, which can hit the release app.",
        True,
    ),
    (
        r"process\s+\\?['\"](nox|nox-app)\\?['\"]",
        "targets a nox process by name in AppleScript, which can hit the release app.",
        True,
    ),
    (
        r"\b(keystroke|key code|key down|click at)\b",
        "sends synthetic input; it lands in whatever app is frontmost, possibly the user's nox.",
        True,
    ),
    (CMD + r"cliclick\b", "sends synthetic input to whatever app is frontmost.", False),
    (
        CMD + r"(pkill|killall)\b[^|;&\n]*\bnox",
        "kills nox by name, which would kill the user's app too. Kill only the PID you started.",
        False,
    ),
]


def blocked(cmd: str) -> str | None:
    applescript = re.search(r"\bosascript\b|System Events", cmd)
    for pattern, why, needs_applescript in RULES:
        if needs_applescript and not applescript:
            continue
        if re.search(pattern, cmd, re.IGNORECASE | re.MULTILINE):
            return why
    # The debug CLI inherits NOX_SOCKET / NOX_TOKEN from the pane and would talk to the user's nox.
    if re.search(r"target/(debug|release)/nox(?![\w.-])", cmd) and not re.search(
        r"NOX_SOCKET=|-u\s+NOX_SOCKET", cmd
    ):
        return "runs the nox CLI with the inherited NOX_SOCKET, so it talks to the user's running nox."
    # The app without a scratch NOX_HOME shares ~/.nox (config, session, socket) with the user's app.
    launches_app = re.search(
        r"target/(debug|release)/nox-app\b|--bin\s+nox-app|scripts/run\.sh|dist/nox\.app", cmd
    ) and not re.search(r"\b(build|bundle\.sh|codesign|ls|cat|plutil)\b", cmd)
    if launches_app and not re.search(r"NOX_HOME=", cmd):
        return "launches the app without a scratch NOX_HOME, so it would share ~/.nox with the user's nox."
    return None


def main() -> int:
    try:
        data = json.load(sys.stdin)
    except json.JSONDecodeError:
        return 0
    if data.get("tool_name") != "Bash":
        return 0
    why = blocked(data.get("tool_input", {}).get("command", ""))
    if why:
        print(f"Blocked (CLAUDE.md, Running the app safely): this command {why} {USE}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
