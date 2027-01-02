import { raw } from "hono/html";

import copy from "../copy.json" with { type: "json" };
import type { Options } from "../lib/engine.ts";
import { bounds, plain, svg } from "../lib/svg.ts";
import { engine } from "./engine.ts";

type Key = Exclude<keyof typeof copy.specimens, "h2" | "intro">;

interface Specimen {
  readonly key: Key;
  /** The number of columns of the grid, which has twelve. */
  readonly span: number;
  readonly characters: number;
  readonly lines: number;
  readonly scale?: number;
  /** The text is set once for each of these options. */
  readonly variants?: readonly Partial<Options>[];
}

const SIZE = 22;

const specimens: readonly Specimen[] = [
  { key: "ruby", span: 4, characters: 12, lines: 5 },
  { key: "emphasis", span: 3, characters: 12, lines: 4 },
  { key: "spacing", span: 5, characters: 12, lines: 6, variants: [{ boxes: true }] },
  { key: "mixed", span: 4, characters: 12, lines: 5 },
  { key: "warichu", span: 4, characters: 14, lines: 5 },
  { key: "notes", span: 4, characters: 14, lines: 9, variants: [{ notes: true }] },
  { key: "table", span: 5, characters: 15, lines: 8, variants: [{ vertical: false }, {}] },
  {
    key: "columns",
    span: 7,
    characters: 13,
    lines: 13,
    scale: 1.25,
    variants: [{ columns: 2, heading: 1.5 }],
  },
];

/** Sets the text of `specimen`, and cuts off the empty part of the page. */
function images({ key, characters, lines, scale = 1.5, variants = [{}] }: Specimen): string {
  const set = variants.map((variant) => {
    const page = engine.set(copy.specimens[key].text, {
      width: characters,
      height: lines,
      size: SIZE,
      line: 1.9,
      grid: true,
      vertical: true,
      ...variant,
    });
    if (page.pages > 1) throw new Error(`the specimen ${key} needs ${page.pages} pages`);
    if (page.missing) throw new Error(`the font has no ${page.missing}, which ${key} needs`);
    const view = bounds(page).map((value) => Math.round(value * 100) / 100);
    return svg(page, view, `width="${Math.round((view[2] ?? 0) * scale)}"`);
  });
  return set.join("");
}

export default function Specimens() {
  let filled = 0;
  return (
    <div class="specimens">
      {specimens.map((specimen) => {
        const { name, note, text } = copy.specimens[specimen.key];
        const isEdge = filled % 12 !== 0;
        filled += specimen.span;
        return (
          <div class={{ spec: true, edge: isEdge }} style={`--w:${specimen.span}`}>
            <h3>{name}</h3>
            <div class="hold" role="img" aria-label={plain(text)}>
              {raw(images(specimen))}
            </div>
            <p>{note}</p>
          </div>
        );
      })}
    </div>
  );
}
