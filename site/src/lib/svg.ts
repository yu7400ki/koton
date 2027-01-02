import type { Page } from "./engine.ts";

/** Returns the SVG elements of `page`: a group of the boxes, if it has any, and a group for each line. */
export function groups(page: Page): string {
  const boxes = page.boxes
    .map(([x, y, width, height]) => `<rect x="${x}" y="${y}" width="${width}" height="${height}"/>`)
    .join("");
  const lines = page.lines.map((line, index) => `<g style="--n:${index}">${line}</g>`).join("");
  return (boxes && `<g class="boxes">${boxes}</g>`) + lines;
}

/** Returns `page` as an SVG image. */
export const svg = (page: Page, attributes = ""): string =>
  `<svg class="set" aria-hidden="true" viewBox="0 0 ${page.width} ${page.height}" preserveAspectRatio="xMaxYMin" ${attributes}>${groups(page)}</svg>`;

/** Returns the rectangle around everything that is drawn on `page`, as `[x, y, width, height]`. */
export function bounds(page: Page): [number, number, number, number] {
  let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];
  const add = (x: number, y: number) => {
    left = Math.min(left, x);
    right = Math.max(right, x);
    top = Math.min(top, y);
    bottom = Math.max(bottom, y);
  };
  for (const line of page.lines) {
    for (const [, matrix = "", path = ""] of line.matchAll(/matrix\((.+?)\)' d='(.+?)'/g)) {
      const [a = 1, b = 0, c = 0, d = 1, e = 0, f = 0] = matrix.split(" ").map(Number);
      for (const [, x, y] of path.matchAll(/(-?[\d.]+) (-?[\d.]+) /g)) {
        add(a * Number(x) + c * Number(y) + e, b * Number(x) + d * Number(y) + f);
      }
    }
    for (const match of line.matchAll(/<rect x='(.+?)' y='(.+?)' width='(.+?)' height='(.+?)'/g)) {
      const [x = 0, y = 0, width = 0, height = 0] = match.slice(1).map(Number);
      add(x, y);
      add(x + width, y + height);
    }
  }
  for (const [x, y, width, height] of page.boxes) {
    add(x, y);
    add(x + width, y + height);
  }
  return [left, top, right - left, bottom - top];
}

/** Returns `text` without the marks for ruby and emphasis. */
export const plain = (text: string) =>
  text.replace(/《《(.+?)》》/g, "$1").replace(/《.+?》|｜/g, "");
