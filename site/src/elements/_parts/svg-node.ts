import type { Page } from "../../lib/engine.ts";
import { svg } from "../../lib/svg.ts";

/** Returns `page` as an SVG node. */
export function svgNode(page: Page, attributes?: string): Element {
  const template = document.createElement("template");
  template.innerHTML = svg(page, undefined, attributes);
  return template.content.firstElementChild!;
}
