import { raw } from "hono/html";

import copy from "../copy.json" with { type: "json" };
import card from "../images/card.png?url";
import { APK, REPOSITORY, SITE } from "../lib/links.ts";
import { version } from "./version.ts";

const author = {
  "@type": "Person",
  name: "yu7400ki",
  url: "https://github.com/yu7400ki",
};

const data = {
  "@context": "https://schema.org",
  "@graph": [
    {
      "@type": "WebSite",
      "@id": `${SITE}/#site`,
      name: "koton",
      url: `${SITE}/`,
      inLanguage: "ja",
    },
    {
      "@type": "SoftwareSourceCode",
      "@id": `${SITE}/#koton`,
      name: "koton",
      description: copy.meta,
      url: `${SITE}/`,
      image: SITE + card,
      codeRepository: REPOSITORY,
      programmingLanguage: ["Rust", "Kotlin"],
      license: ["https://spdx.org/licenses/MIT", "https://spdx.org/licenses/Apache-2.0"],
      version,
      keywords: ["日本語組版", "組版ライブラリ", "縦書き", "ルビ", "禁則", "JLREQ"],
      author,
      sameAs: [REPOSITORY, "https://crates.io/crates/koton", "https://docs.rs/koton"],
    },
    {
      "@type": "MobileApplication",
      "@id": `${SITE}/#app`,
      name: copy.app.h2,
      description: copy.app.intro,
      url: `${SITE}/#app`,
      operatingSystem: "Android 12+",
      applicationCategory: "ReferenceApplication",
      downloadUrl: APK,
      offers: { "@type": "Offer", price: 0, priceCurrency: "JPY" },
      author,
    },
  ],
};

export default function Metadata() {
  return (
    <>
      <title>{copy.title}</title>
      <meta name="description" content={copy.meta} />
      <link rel="canonical" href={`${SITE}/`} />
      <link rel="alternate" type="text/markdown" href="/index.md" />
      <meta property="og:type" content="website" />
      <meta property="og:site_name" content="koton" />
      <meta property="og:locale" content="ja_JP" />
      <meta property="og:url" content={`${SITE}/`} />
      <meta property="og:title" content={copy.title} />
      <meta property="og:description" content={copy.meta} />
      <meta property="og:image" content={SITE + card} />
      <meta property="og:image:width" content="1200" />
      <meta property="og:image:height" content="630" />
      <meta property="og:image:alt" content={copy.alt.card} />
      <meta name="twitter:card" content="summary_large_image" />
      <script type="application/ld+json">{raw(JSON.stringify(data))}</script>
    </>
  );
}
