import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import copy from "../src/copy.json" with { type: "json" };
import type { Options } from "../src/lib/engine.ts";
import { engine } from "../src/lib/node-engine.ts";
import { bounds, groups } from "../src/lib/svg.ts";

interface Specimen {
  readonly characters: number;
  readonly lines: number;
  readonly scale?: number;
  /** The text is set once for each of these options. */
  readonly variants?: readonly Partial<Options>[];
}

const SIZE = 22;

const specimens: Record<Exclude<keyof typeof copy.specimens, "h2">, Specimen> = {
  ruby: { characters: 12, lines: 5 },
  emphasis: { characters: 12, lines: 4 },
  spacing: { characters: 12, lines: 6, variants: [{ boxes: true }] },
  mixed: { characters: 12, lines: 5 },
  warichu: { characters: 14, lines: 5 },
  notes: { characters: 14, lines: 9, variants: [{ notes: true }] },
  table: { characters: 15, lines: 8, variants: [{ vertical: false }, {}] },
  columns: {
    characters: 13,
    lines: 13,
    scale: 1.25,
    variants: [{ columns: 2, heading: 1.5 }],
  },
};

/** Writes the images of the specimens to `directory`, and `specimens.json` with their names and sizes. */
export function writeSpecimens(directory: string) {
  const images = join(directory, "specimens");
  rmSync(images, { recursive: true, force: true });
  mkdirSync(images);
  const list = Object.entries(specimens).map(([key, specimen]) => {
    const { variants = [{}] } = specimen;
    const files = variants.map((variant, index) => {
      const { image, ...size } = draw(key as keyof typeof specimens, specimen, variant);
      const name = `${key}-${index}.svg`;
      writeFileSync(join(images, name), image);
      return { name, ...size };
    });
    return [key, files];
  });
  writeFileSync(join(directory, "specimens.json"), JSON.stringify(Object.fromEntries(list)));
}

/** Sets the text of `specimen`, and cuts off the empty part of the page. */
function draw(
  key: keyof typeof specimens,
  { characters, lines, scale = 1.5 }: Specimen,
  variant: Partial<Options>,
) {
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
  // The lines of the boxes are half outside the rectangle.
  const [x, y, across, down] = bounds(page);
  const view = [x - 1, y - 1, across + 2, down + 2].map((value) => Math.round(value * 100) / 100);
  const [width, height] = [view[2]!, view[3]!].map((value) => Math.round(value * scale));
  const style =
    "<style>.boxes{fill:none;stroke:#1f8a88;opacity:.75}.boxes rect{vector-effect:non-scaling-stroke}</style>";
  const image = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${view.join(" ")}" width="${width}" height="${height}" fill="#1d3b6b">${style}${groups(page)}</svg>\n`;
  return { image, width: width!, height: height! };
}
