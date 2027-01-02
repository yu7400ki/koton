import { markdown, page } from "../markdown.ts";

export const prerender = true;

export const GET = markdown(page);
