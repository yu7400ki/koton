import { llms, markdown } from "../markdown.ts";

export const prerender = true;

export const GET = markdown(llms);
