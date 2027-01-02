import copy from "../copy.json" with { type: "json" };
import { openingOptions, type Opening } from "../lib/opening.ts";
import { plain, svg } from "../lib/svg.ts";
import { engine } from "../lib/node-engine.ts";

const heads = copy.opening.title.split("\n");
const longestHead = Math.max(...heads.map((head) => plain(head).length));

export const text = `${heads.map((head) => `# ${head}`).join("\n")}\n\n${copy.opening.lead}`;
export const title = plain(heads.join(""));

/** Finds the largest heading and the shortest line with which the whole text is on one page. */
function fit(base: Omit<Opening, "shortest" | "heading"> & { most: number }) {
  const fits = (heading: number, length: number) =>
    engine.set(text, openingOptions({ ...base, heading }, length)).pages === 1;
  let heading = Math.min(base.most, (base.longest * 0.88) / longestHead);
  while (heading > 2 && !fits(heading, base.longest)) heading -= 0.1;
  let [low, high] = [6, base.longest];
  while (high - low > 0.25) {
    const middle = (low + high) / 2;
    if (fits(heading, middle)) high = middle;
    else low = middle;
  }
  const { longest, width, line } = base;
  const opening: Opening = { longest, width, line, heading, shortest: high };
  return { opening, image: svg(engine.set(text, openingOptions(opening, longest))) };
}

export const wide = fit({ longest: 27, width: 40, line: 1.9, most: 4.4 });
export const narrow = fit({ longest: 34, width: 18, line: 1.75, most: 3.9 });
