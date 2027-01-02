// Writes the files of `src/generated`, which the site is built from: the layout for the browser, the font with only
// the characters of the site, the images of the specimens, and the licenses of everything that the site distributes.

import { execFileSync } from "node:child_process";
import {
  copyFileSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  realpathSync,
  writeFileSync,
} from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";

import subsetFont from "subset-font";

const SITE = dirname(import.meta.dirname);
const ROOT = dirname(SITE);
const GENERATED = join(SITE, "src/generated");
const FONTS = join(ROOT, "android/aozora/src/main/assets/fonts");
const TARGET = "wasm32-unknown-unknown";

mkdirSync(GENERATED, { recursive: true });
buildLayout();
await cutFont();
// The module reads the layout and the font.
(await import("./specimens.ts")).writeSpecimens(GENERATED);
collectLicenses();

function cargo(...args: string[]): string {
  return execFileSync("cargo", args, {
    cwd: ROOT,
    encoding: "utf8",
    maxBuffer: 1 << 28,
    stdio: ["ignore", "pipe", "inherit"],
  });
}

function buildLayout() {
  const strip = ["--config", "profile.dist.strip=true"];
  cargo(
    "build",
    "--locked",
    "--package=koton-site",
    "--profile=dist",
    `--target=${TARGET}`,
    ...strip,
  );
  const { target_directory } = JSON.parse(
    cargo("metadata", "--locked", "--no-deps", "--format-version=1"),
  ) as { target_directory: string };
  copyFileSync(
    join(target_directory, TARGET, "dist/koton_site.wasm"),
    join(GENERATED, "koton.wasm"),
  );
  copyFileSync(join(SITE, "wasm/koton.d.wasm.ts"), join(GENERATED, "koton.d.wasm.ts"));
}

async function cutFont() {
  const font = readFileSync(join(FONTS, "NotoSerifJP-Regular.otf"));
  const range = (first: number, last: number) =>
    String.fromCodePoint(...Array.from({ length: last - first + 1 }, (_, index) => first + index));
  // With ASCII, the punctuation, the kana and the full-width forms, short changes need no other font.
  const typed = range(0x20, 0x7e) + range(0x3000, 0x30ff) + range(0xff01, 0xff5e);
  const emphasis = "﹅•";
  const text = readFileSync(join(SITE, "src/copy.json"), "utf8") + typed + emphasis;
  writeFileSync(
    join(GENERATED, "sample.otf"),
    await subsetFont(font, text, { targetFormat: "sfnt" }),
  );
}

interface Part {
  readonly name: string;
  readonly license: string;
  readonly texts: readonly string[];
}

function collectLicenses() {
  const parts = [
    {
      name: "Noto Serif JP",
      license: "OFL-1.1",
      texts: [read(join(FONTS, "NotoSerifJP-LICENSE.txt"))],
    },
    {
      name: "Rust Standard Library",
      license: "MIT OR Apache-2.0",
      texts: [read(join(ROOT, "LICENSE-APACHE"))],
    },
    ...crates(),
    ...["sobria", "@solidjs/signals", "seroval"].map(npmPackage),
  ];
  const namesOfText = new Map<string, string[]>();
  for (const { name, texts } of parts) {
    if (texts.length === 0) throw new Error(`${name} has no text of its license`);
    for (const text of texts) namesOfText.set(text, [...(namesOfText.get(text) ?? []), name]);
  }
  const list = parts.map(({ name, license }) => `${name}: ${license}`).join("\n");
  const texts = [...namesOfText].map(
    ([text, names]) => `${"-".repeat(80)}\n${names.join(", ")}\n\n${text}\n`,
  );
  writeFileSync(join(GENERATED, "licenses.txt"), `${list}\n\n${texts.join("\n")}`);
}

function read(path: string): string {
  return readFileSync(path, "utf8").replaceAll("\r\n", "\n").trim();
}

/** Returns the texts of the licenses in the directory of a package. */
function textsIn(directory: string): string[] {
  return readdirSync(directory, { withFileTypes: true })
    .filter((file) => file.isFile() && /^(licen[cs]e|copying|copyright|notice)/i.test(file.name))
    .map((file) => read(join(directory, file.name)));
}

/** Returns the crates whose code is in the layout for the browser. */
function crates(): Part[] {
  const tree = cargo(
    "tree",
    "--locked",
    "--package=koton-site",
    `--target=${TARGET}`,
    "--edges=normal,no-proc-macro",
    "--prefix=none",
    "--format={p}",
  );
  const names = new Set(tree.split("\n").map((line) => line.split(" ").slice(0, 2).join(" ")));
  const { packages } = JSON.parse(cargo("metadata", "--locked", "--format-version=1")) as {
    packages: { name: string; version: string; license: string; manifest_path: string }[];
  };
  return packages
    .filter(({ name, version }) => name !== "koton-site" && names.has(`${name} v${version}`))
    .map(({ name, version, license, manifest_path }) => ({
      name: `${name} ${version}`,
      license,
      texts: textsIn(dirname(manifest_path)),
    }));
}

/** Returns a package whose code is in the scripts of the site. All of them are dependencies of sobria. */
function npmPackage(name: string): Part {
  const sobria = realpathSync(join(SITE, "node_modules/sobria"));
  const paths = createRequire(join(sobria, "package.json")).resolve.paths(name)!;
  const directory = [sobria, ...paths.map((path) => join(path, name))].find((path) => {
    try {
      return (
        (JSON.parse(readFileSync(join(path, "package.json"), "utf8")) as { name: string }).name ===
        name
      );
    } catch {
      return false;
    }
  });
  if (directory === undefined) throw new Error(`${name} is not installed`);
  const { version, license } = JSON.parse(
    readFileSync(join(directory, "package.json"), "utf8"),
  ) as {
    version: string;
    license: string;
  };
  return { name: `${name} ${version}`, license, texts: textsIn(directory) };
}
