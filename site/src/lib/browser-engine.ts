import wholeUrl from "../../../android/aozora/src/main/assets/fonts/NotoSerifJP-Regular.otf?url";
import sampleUrl from "../generated/sample.otf?url";
import { createEngine, type Engine } from "./engine.ts";

async function bytes(url: string): Promise<Uint8Array> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url}: ${response.status}`);
  return new Uint8Array(await response.arrayBuffer());
}

/** Returns a function that calls `load` once, and again after it failed. */
function once<T>(load: () => Promise<T>): () => Promise<T> {
  let result: Promise<T> | undefined;
  return () =>
    (result ??= load().catch((error: unknown) => {
      result = undefined;
      throw error;
    }));
}

async function loadWith(fontUrl: string): Promise<Engine> {
  return createEngine(...(await Promise.all([import("../generated/koton.wasm"), bytes(fontUrl)])));
}

/** Loads the engine of the page, whose font has the characters of the samples. */
export const loadEngine: () => Promise<Engine> = once(() => loadWith(sampleUrl));

/** Loads the font with all characters, for every engine of the page. */
export const loadWholeFont: () => Promise<Engine> = once(async () => {
  await loadEngine();
  return loadWith(wholeUrl);
});
