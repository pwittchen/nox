# nox website

Static site, served and bundled with [Bun](https://bun.sh): the landing page (`index.html`,
`script.js`) and the user documentation (`docs.html`, `docs.css`, `docs.js`, served at `/docs`).
Both pages share `style.css` and the theme toggle in `theme.js`.

```sh
bun run dev       # dev server with hot reload (http://localhost:3000)
bun run build     # production build into dist/
bun run preview   # build, then serve dist/ (PORT env var, default 3000)
```

Look: minimal, on top of the app's `nox` palette (the colour tokens in `style.css` mirror SPEC.md §9;
don't change them): plain type, hairline borders (`--line`), one filled button, no feature cards, glows or
scroll effects. The window preview is the only animation and keeps the active theme's own colours so
it looks like the app; it starts in the dark `nox` palette on light pages too, and the chips below it
switch themes (`nox-light` is the light one). The landing page stays short; details (shortcuts, config, agents) belong in
the docs.

The version link in the download section is plain HTML; the release workflow bumps it (and the
version in the `cargo test` demo in `script.js`) via `scripts/release/set_website_version.sh`.
`llms.txt` (an [llmstxt.org](https://llmstxt.org) index), `llms-full.txt` (features, agent CLI,
shortcuts and config in plain text) and `robots.txt` are copied into `dist/` as is. Keep the
`llms` files and `docs.html` in sync with `index.html` and SPEC.md.

`bun run dev` (`dev.ts`) serves the docs at `/docs` and `/docs/`; the build writes `dist/docs.html` plus a copy at
`dist/docs/index.html` (asset paths one level up), so `/docs` works on any static server too.

Pushes to `master` that touch `website/` deploy the built site to the VPS
(`.github/workflows/deploy-website.yml`); so does every stable release. `#no-deploy` in the
commit message skips it.
