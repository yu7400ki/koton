import copy from "../copy.json" with { type: "json" };
import { APK, REPOSITORY, SITE } from "../lib/links.ts";
import { plain } from "../lib/svg.ts";
import android from "./android.html?raw";
import rust from "./rust.html?raw";
import { withVersion } from "./version.ts";

const { opening, specimens, start, app, guide, footer, notFound } = copy;

/** Returns a route whose file has `text` as Markdown. */
export const markdown = (text: string) => () =>
  new Response(text, { headers: { "Content-Type": "text/markdown; charset=utf-8" } });

const list = (items: readonly string[]) => items.map((item) => `- ${item}`).join("\n");

const code = (language: string, html: string) => {
  const text = withVersion(html)
    .replace(/<\/?[bi]>/g, "")
    .replaceAll("&lt;", "<")
    .replaceAll("&gt;", ">")
    .replaceAll("&amp;", "&");
  return `\`\`\`${language}\n${text}\n\`\`\``;
};

const { h2: _, ...features } = specimens;

const links = [
  `[${start.docs}](https://docs.rs/koton)`,
  `[README](${REPOSITORY}/blob/main/README.md)`,
  `[${start.samples} (Android)](${REPOSITORY}/tree/main/android/sample/src/main/kotlin/samples)`,
  `[${start.samples} (Rust)](${REPOSITORY}/tree/main/crates/koton/examples)`,
];

const packages = [
  "[crates.io: koton](https://crates.io/crates/koton)",
  "[Maven Central: me.yu7400ki.koton](https://central.sonatype.com/namespace/me.yu7400ki.koton)",
  `[GitHub](${REPOSITORY})`,
];

/** When to use koton, and when to use something else. */
const choice = `## ${guide.useHeading} (When to use)

${list(guide.use)}

## ${guide.avoidHeading} (When not to use)

${list(guide.avoid)}`;

export const page = `# ${plain(opening.title.replace("\n", ""))} koton

> ${guide.summary}

${start.what}

${withVersion(start.limits)}

${choice}

## ${guide.featuresHeading}

${list(Object.values(features).map(({ name, note }) => `${name}: ${note}`))}

## ${start.h2}

### Android

${code("kotlin", android)}

### Rust

${code("rust", rust)}

${list([...links, ...packages])}

## ${app.h2}

${app.intro}

${list([`[${app.button}](${APK}) (${app.about})`, `[${app.source}](${REPOSITORY}/tree/main/android/aozora)`])}

---

${footer.license}
`;

export const llms = `# koton

> ${guide.summary}

${choice}

## ${guide.docsHeading}

${list([`[koton](${SITE}/index.md)`, ...links])}

## ${guide.packagesHeading}

${list(packages)}

## ${app.h2}

${list([`[${app.h2}](${REPOSITORY}/tree/main/android/aozora): ${app.intro}`])}
`;

export const missing = `# ${notFound.title}

${list([`[${notFound.link}](${SITE}/)`, `[llms.txt](${SITE}/llms.txt)`])}
`;
