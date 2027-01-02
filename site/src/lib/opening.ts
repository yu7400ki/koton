import type { Options } from "./engine.ts";

/** How the opening text is set. The lengths are in characters of the body text. */
export interface Opening {
  /** The longest line, which fills the height of the opening. */
  readonly longest: number;
  /** The shortest line with which the whole text is on the page. */
  readonly shortest: number;
  readonly width: number;
  readonly line: number;
  readonly heading: number;
}

const SIZE = 20;

/** Returns the options that set the opening text in lines of `length` characters. */
export const openingOptions = (opening: Omit<Opening, "shortest">, length: number): Options => ({
  width: opening.width * SIZE,
  height: length * SIZE,
  size: SIZE,
  line: opening.line,
  heading: opening.heading,
  vertical: true,
  boxes: true,
});
