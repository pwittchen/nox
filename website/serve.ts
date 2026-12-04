// Serves the production build from dist/ (run `bun run build` first).
const root = new URL("./dist/", import.meta.url).pathname;
const port = Number(process.env.PORT ?? 3000);

Bun.serve({
  port,
  async fetch(req) {
    let path = decodeURIComponent(new URL(req.url).pathname);
    if (path.endsWith("/")) path += "index.html";
    if (path.includes("..")) return new Response("Bad request", { status: 400 });
    let file = Bun.file(root + path.slice(1));
    // `/docs` is the folder `docs/` (as on the server): serve its index.html.
    if (!(await file.exists()) && !path.split("/").pop()!.includes(".")) {
      file = Bun.file(`${root}${path.slice(1)}/index.html`);
    }
    return (await file.exists()) ? new Response(file) : new Response("Not found", { status: 404 });
  },
});

console.log(`nox website: http://localhost:${port}`);
