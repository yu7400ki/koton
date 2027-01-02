import manifest from "../../../Cargo.toml?raw";

const version = /^version = "(.+)"$/m.exec(manifest)?.[1];
if (version === undefined) throw new Error("Cargo.toml has no version");

/** Returns `text` with the version of koton in the place of `{version}`. */
export const withVersion = (text: string): string => text.replaceAll("{version}", version);
