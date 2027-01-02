// The functions of `src/lib.rs`.

export const memory: WebAssembly.Memory;
export function allocate(length: number): number;
export function set_font(pointer: number, length: number): number;
export function lay_out(
  pointer: number,
  length: number,
  width: number,
  height: number,
  size: number,
  line: number,
  heading: number,
  columns: number,
  flags: number,
  page: number,
): number;
export function output(): number;
