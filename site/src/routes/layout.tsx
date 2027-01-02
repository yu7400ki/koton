import "../styles/page.css";
import type { LayoutProps } from "sobria/router";

import icon from "../../../assets/logo/icon.svg?url";
import logo from "../../../assets/logo/logo-dark.svg?url";
import copy from "../copy.json" with { type: "json" };
import TopBar from "../elements/top-bar.tsx";
import licenses from "../generated/licenses.txt?url";
import { REPOSITORY } from "../lib/links.ts";

const FONTS =
  "https://fonts.googleapis.com/css2?family=IBM+Plex+Mono&family=IBM+Plex+Sans+JP:wght@400;700&display=swap";

export default function Layout(props: LayoutProps) {
  return (
    <html lang="ja">
      <head>
        <meta name="viewport" content="width=device-width, initial-scale=1" />
        <title>koton</title>
        <meta name="description" content={copy.meta} />
        <link rel="icon" href={icon} />
        <link rel="preconnect" href="https://fonts.googleapis.com" />
        <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="" />
        <link rel="stylesheet" href={FONTS} />
      </head>
      <body>
        <header>
          <TopBar>
            <a href="/">
              <img src={logo} alt="koton" />
            </a>
            <nav>
              <a href="/#specimens" class="wide">
                {copy.specimens.h2}
              </a>
              <a href="/#bench" class="wide">
                {copy.bench.h2}
              </a>
              <a href="/#start" class="wide">
                {copy.start.h2}
              </a>
              <a href="/#app">{copy.app.h2}</a>
              <a href={REPOSITORY}>GitHub</a>
            </nav>
          </TopBar>
        </header>
        <main>{props.children}</main>
        <footer>
          <div class="wrap">
            <img src={logo} alt="koton" />
            <nav>
              <a href={REPOSITORY}>GitHub</a>
              <a href="https://crates.io/crates/koton">crates.io</a>
              <a href="https://docs.rs/koton">docs.rs</a>
              <a href={licenses}>{copy.footer.licenses}</a>
            </nav>
            <p>{copy.footer.license}</p>
          </div>
        </footer>
      </body>
    </html>
  );
}
