// Dev server with hot reload. Serves the docs at both `/docs` and `/docs/` (the links use the
// trailing slash, as on the production server).
import index from "./index.html";
import docs from "./docs.html";

const port = Number(process.env.PORT ?? 3000);

Bun.serve({
  port,
  development: { hmr: true },
  routes: {
    "/": index,
    "/docs": docs,
    "/docs/": docs,
  },
  fetch() {
    return new Response("Not found", { status: 404 });
  },
});

console.log(`nox website (dev): http://localhost:${port}`);
