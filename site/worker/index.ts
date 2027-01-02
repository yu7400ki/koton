import { Hono } from "hono";
import { accepts } from "hono/accepts";

interface Assets {
  fetch(request: Request | URL): Promise<Response>;
}

const app = new Hono<{ Bindings: { ASSETS: Assets } }>();

app.get("*", async (c) => {
  const type = accepts(c, {
    header: "Accept",
    supports: ["text/html", "text/markdown"],
    default: "text/html",
  });
  const isMarkdown = type === "text/markdown";
  const isHome = c.req.path === "/";
  const path = isHome ? (isMarkdown ? "/index.md" : "/") : isMarkdown ? "/404.md" : "/404";
  const url = new URL(path, c.req.url);
  const page = await c.env.ASSETS.fetch(isHome ? new Request(url, c.req.raw) : url);
  const response = new Response(page.body, isHome ? page : { status: 404, headers: page.headers });
  response.headers.append("Vary", "Accept");
  return response;
});

export default app;
