/** A page of laid out text. */
export interface Page {
  /** The number of pages of the whole text. */
  readonly pages: number;
  readonly width: number;
  readonly height: number;
  /** The SVG elements of each line. */
  readonly lines: readonly string[];
  /** The `[x, y, width, height]` of each character, if the options ask for them. */
  readonly boxes: readonly (readonly [number, number, number, number])[];
  /** The characters that the font does not have. */
  readonly missing: string;
}

export interface Options {
  readonly width: number;
  readonly height: number;
  readonly size: number;
  /** The height of a line, in sizes of the characters. */
  readonly line: number;
  /** The size of a heading, in sizes of the characters. */
  readonly heading?: number;
  readonly columns?: number;
  readonly vertical?: boolean;
  /** Whether the notes are at the end of their page. */
  readonly notes?: boolean;
  readonly boxes?: boolean;
  /** Whether `width` is the number of characters in a line, and `height` the number of lines. */
  readonly grid?: boolean;
  /** The index of the page to return. */
  readonly page?: number;
}

export interface Engine {
  set(text: string, options: Options): Page;
}

/** Returns an engine that sets text in `font`. It replaces the earlier engine of the same `wasm`. */
export function createEngine(
  wasm: typeof import("../generated/koton.wasm"),
  font: Uint8Array,
): Engine {
  const put = (bytes: Uint8Array): [pointer: number, length: number] => {
    const pointer = wasm.allocate(bytes.length);
    new Uint8Array(wasm.memory.buffer, pointer, bytes.length).set(bytes);
    return [pointer, bytes.length];
  };
  if (!wasm.set_font(...put(font))) throw new Error("the font cannot be read");
  return {
    set(text, options) {
      const { vertical, notes, boxes, grid } = options;
      const length = wasm.lay_out(
        ...put(new TextEncoder().encode(text)),
        options.width,
        options.height,
        options.size,
        options.line,
        options.heading ?? 1.4,
        options.columns ?? 1,
        (vertical ? 1 : 0) | (notes ? 2 : 0) | (boxes ? 4 : 0) | (grid ? 8 : 0),
        options.page ?? 0,
      );
      const json = new Uint8Array(wasm.memory.buffer, wasm.output(), length);
      const result = JSON.parse(new TextDecoder().decode(json)) as Page | { error: string };
      if ("error" in result) throw new Error(result.error);
      return result;
    },
  };
}
