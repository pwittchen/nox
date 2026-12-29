# Changelog

## 0.8.2 — 2026-12-29

- Update zbus to 5.19.1 and drop its audit ignore (c9b6ea8)
- Link to the website under wittchen.io/p/nox (e22ce18)
- Point the website to its address on wittchen.io (1e3ffbb)
- Use the DataFast code of wittchen.io on the website (76ae278)
- Remove the website deploy workflow (7c2ad17)
- Ignore the Linux-only zbus advisory in cargo audit #no-deploy (4f055e2)
- Update README.md (31b39f5)
- Remove the app version from the website and its deploy from releases (8853eac)
- Add aictl to the More apps links in the website footer (043118f)

## 0.8.1 — 2026-12-25

- Update the aictl icon to its new logo #no-deploy (ec84555)

## 0.8.0 — 2026-12-22

- Add six more attention sounds to choose from (26a5fbb)
- Cancel a running website deploy when a newer one starts (50175c5)
- Turn the copy animation on by default (62cdc0c)
- Ignore the new git2 advisory in cargo audit (7c1fa7f)
- Add copy and paste animations to the terminal (1db80e0)
- Remove the second demo video from the website (2336daf)
- Keep the website's mock and code block dark in light mode (8ccbf85)
- Add a subtle shadow under the website's app window in light mode (5af33e6)
- Use UI font for the contact role line on the website (2a13d80)
- Stop the website preview from flashing dark in light mode (d6f6a9a)
- Make the website more minimal (bd6c465)
- Remove the dotted section labels above the website headings (6790989)
- Restyle the website in a Linear-style look with section labels, a release notes pill in the hero and cards lit under the cursor (89973f4)

## 0.7.3 — 2026-12-19

- Detect Grok Build behind its versioned binary (635431d)

## 0.7.2 — 2026-12-19

- Add Grok CLI agent icon (68131f0)

## 0.7.1 — 2026-12-17

- Show when an idle agent still has background work (21dbb34)
- Add theme chips under the website's window preview (98cee4e)

## 0.7.0 — 2026-12-13

- Make tab pill borders a setting (d326d42)
- Add a setting to hide the title bar (b81253c)
- Match the website's contact section to zora's (12db7f3)
- Lay the website's contact box out horizontally (0068772)

## 0.6.0 — 2026-12-11

- Add Skills and Subagents pickers with a preview sheet (5b7d972)

## 0.5.0 — 2026-12-09

- Update serde_json and serde to fix cargo audit advisories (e89ff5d)
- Turn window transparency off by default (e2b43a0)
- Keep AI agents from driving the user's running nox (e67d0ec)
- Ask before closing a workspace even when nothing runs (b2dcd10)
- Show workspace colors in the Switch Workspace palette (20cce8f)
- Add a transparent window chrome setting (446b25d)
- Remove the Product Hunt badge from the website and README (d970dac)
- Add a second promo video to the website (eefe337)
- Serve the docs at /docs/ in the website dev server (4ad87ea)
- Trim the website's top menu to features, docs and install (8516c7f)
- Link the other apps from the website footer (29861b9)
- Link the website to the new demo video (0cd3658)

## 0.4.1 — 2026-12-04

- Ask AppKit for the traffic-light size only on the main thread (42d18da)
- Inset the command palette rows evenly (311b833)
- Drop the border from the single-workspace icon (ed7b13f)
- Keep the traffic lights small and centred in every build (fd1f079)
- Add the "Lights out" promo video (821e1ed)

## 0.4.0 — 2026-12-04

- Let a tab move to a window of its own (10e9922)
- Link the docs page with a trailing slash (db8873a)
- Fix CLI command formatting in the docs (9fe8d2b)
- Add a documentation page to the website (0b0909d)

## 0.3.1 — 2026-12-04

- Let the bundled app icon follow the macOS icon style (84025f7)

## 0.3.0 — 2026-12-03

- Update pin-project-lite to 0.2.19 (4b8978c)
- Show clipped tab titles in a hover hint (f5c3a23)

## 0.2.12 — 2026-12-02

- Check for missing fonts off the main thread (f4c4d70)
- Keep font listing and loading off the Settings main thread (45f745b)

## 0.2.11 — 2026-12-02

- Stop listing installed fonts on every Settings redraw (6f027f1)
- Fall back to MesloLGS NF for prompt icons in the terminal (aec1ac2)
- Fix race in foreground_and_busy test (2268731)

## 0.2.10 — 2026-12-02

- Mention OpenMono among the bundled fonts on the website (23b4943)
- Bundle OpenMono as a terminal font (da19d2a)
- added AGENTS.md (bea217b)
- Switch Product Hunt badges to the follow variant (bbba2fa)

## 0.2.9 — 2026-12-01

- Add mikr.us CLI icon (68bab0b)

## 0.2.8 — 2026-11-30

- Detect agents launched through shell scripts (1b23f6a)

## 0.2.7 — 2026-11-30

- Add Junie agent icon (718ee7a)

## 0.2.6 — 2026-11-30

- Link the project website in the About window (ff61594)

## 0.2.5 — 2026-11-29

- Add icons to the Settings sidebar sections (4443bdc)
- Add a Product Hunt gallery image with agents (d442948)
- Add a Product Hunt badge to the website and README (145214d)
- Add a demo video modal to the website (a27c1ba)
- Add a demo video of nox (2ec6130)
- Add Product Hunt gallery images and app screenshots (3b14114)

## 0.2.4 — 2026-11-28

- Replace the sidebar divider line with a centered grip (5d11275)

## 0.2.3 — 2026-11-28

- Confirm every link open and fix crash on invalid URLs (e318e82)
- Ask before opening links on Ctrl-click (ea64655)

## 0.2.2 — 2026-11-27

- Update url and libz-sys to fix cargo audit advisories (f8d7e04)
- Add security-deps-fix Claude Code skill (2e3cd5d)

## 0.2.1 — 2026-11-10

- Show only a stack icon in the workspace chip with one workspace (320d1ae)
- Add Google Antigravity and aictl agent icons (089c83c)
- moved design doc for remote agents into docs/design/ dir #no-deploy (6b8d8c1)
- Add design doc for remote agents over SSH #no-deploy (d925d8d)
- Add Datafast analytics to the website (f3beccd)
- Add LinkedIn promo graphic (97712b4)

## 0.2.0 — 2026-11-09

- Make the overlay scrollbar draggable (3a56222)
- Update README.md (80aa3ee)
- Link the website in the README (05547c0)
- Deploy the website to the VPS (07b918f)
- Skip CI for website-only changes #no-deploy (4f51a98)
- Add a contact link to the website menu (eb169ec)
- Update the website version on release (0d4331a)
- Stop adding an empty [Unreleased] section to the changelog on release (373d520)

## 0.1.3 — 2026-11-09

- Let Option type national characters on non-US keyboard layouts (12a9215)
- Lowercase the slogan in the website download section #no-deploy (87a15d4)
- Add a static website built with Bun #no-deploy (a91d9d9)
- Update CHANGELOG.md (050e7b3)

## 0.1.2 — 2026-11-08

- nox updates itself: nox → Check for Updates…, the palette, the About window and Settings check
  GitHub Releases, then download, verify (SHA-256 + Developer ID signature) and install the
  update with a relaunch. A daily automatic check is on by default (`app.check_for_updates`).
- Quitting asks "Quit nox?" first, also when nothing is running; turn it off with
  `app.confirm_quit` (Settings → General). The window's close button hides nox; the
  Dock icon brings it back.

## 0.1.1 — 2026-11-08

- Show the Claude icon while Claude Code is working (757cb49)
- Keep Claude's agent state correct when hooks miss a turn (5436c3e)
- Add install and update instructions to the README (5618d8a)
- Take the release version from the git tag and update the changelog (c6f87d7)

## 0.1.0 — 2026-11-08

First implementation of SPEC.md: GPUI terminal with splits, tabs (top / bottom / sidebar),
workspaces with project files, session restore with agent resume, agent detection and state,
the `nox` CLI and MCP server for agent cooperation (messages, claims, waits, spawn), command
palette, Settings window, 17 bundled themes, 10 bundled font families, attention chime and
notifications. See ROADMAP.md for what's still missing.
