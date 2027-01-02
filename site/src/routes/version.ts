import manifest from "../../../Cargo.toml?raw";

const match = /^version = "(.+)"$/m.exec(manifest)?.[1];
if (match === undefined) throw new Error("Cargo.toml has no version");

/** The version of koton. */
export const version: string = match;

/** Returns `text` with the version of koton in the place of `{version}`. */
export const withVersion = (text: string): string => text.replaceAll("{version}", version);
