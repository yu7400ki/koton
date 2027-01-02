import { SITE } from "../../lib/links.ts";

export const prerender = true;

export const GET = () => new Response(`User-agent: *\nAllow: /\n\nSitemap: ${SITE}/sitemap.xml\n`);
