/// <reference types="node" />

import { readFile } from "node:fs/promises";

import { createEngine } from "../lib/engine.ts";

const read = (name: string) => readFile(`src/generated/${name}`);

const { instance } = await WebAssembly.instantiate(await read("koton.wasm"));

/** The engine that sets the text of the page while the site is built. */
export const engine = createEngine(
  instance.exports as unknown as typeof import("../generated/koton.wasm"),
  await read("sample.otf"),
);
