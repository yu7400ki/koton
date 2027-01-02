import { raw } from "hono/html";

import copy from "../copy.json" with { type: "json" };
import Bench from "../elements/bench.tsx";
import OpeningSheet from "../elements/opening-sheet.tsx";
import icon from "../images/aozora.svg?url";
import reader from "../images/reader.webp?url";
import shelf from "../images/shelf.webp?url";
import work from "../images/work.webp?url";
import { APK, REPOSITORY } from "../lib/links.ts";
import { plain } from "../lib/svg.ts";
import android from "./android.html?raw";
import { narrow, text, title, wide } from "./opening.ts";
import rust from "./rust.html?raw";
import shape from "./shape.svg?raw";
import Specimens from "./specimens.tsx";
import { withVersion } from "./version.ts";

export default function Page() {
  const { opening, specimens, bench, start, app, alt } = copy;
  return (
    <>
      <section class="opening">
        {raw(shape)}
        <div class="sr">
          <h1>{title}</h1>
          <p>{plain(opening.lead)}</p>
        </div>
        <OpeningSheet
          text={text}
          grip={opening.grip}
          toggle={opening.toggle}
          wide={wide.opening}
          narrow={narrow.opening}
        >
          <div class="wide-only">{raw(wide.image)}</div>
          <div class="narrow-only">{raw(narrow.image)}</div>
        </OpeningSheet>
      </section>
      <section class="band" id="specimens">
        <div class="wrap">
          <h2>{specimens.h2}</h2>
          <Specimens />
        </div>
      </section>
      <section class="band bench" id="bench">
        <div class="wrap">
          <Bench words={bench}>
            <h2>{bench.h2}</h2>
          </Bench>
        </div>
      </section>
      <section class="band code" id="start">
        <div class="wrap">
          <div>
            <h2>{start.h2}</h2>
            <p>{start.what}</p>
            <p>{withVersion(start.limits)}</p>
          </div>
          <div>
            <div class="seg">
              <label>
                <input type="radio" name="lang" id="android" checked />
                <span>Android</span>
              </label>
              <label>
                <input type="radio" name="lang" id="rust" />
                <span>Rust</span>
              </label>
            </div>
            <pre class="android">{raw(withVersion(android))}</pre>
            <pre class="rust">{raw(rust)}</pre>
            <div class="links">
              <a href="https://docs.rs/koton">{start.docs}</a>
              <a href={`${REPOSITORY}/tree/main/android/sample/src/main/kotlin/samples`}>
                {start.samples}
              </a>
            </div>
          </div>
        </div>
      </section>
      <section class="band aozora" id="app">
        <div class="wrap">
          <div class="say">
            <img class="icon" src={icon} alt="" />
            <h2>{app.h2}</h2>
            <p>{app.intro}</p>
            {APK === undefined ? (
              <p class="soon">{app.soon}</p>
            ) : (
              <>
                <a class="button" href={APK}>
                  {app.button}
                </a>
                <small>{app.about}</small>
                <ol>
                  {app.steps.map((step) => (
                    <li>{step}</li>
                  ))}
                </ol>
              </>
            )}
            <small>
              <a href={`${REPOSITORY}/tree/main/android/aozora`}>{app.source}</a>
            </small>
          </div>
          <div class="phones" tabindex="0" role="group" aria-label={app.h2}>
            <img src={reader} width="640" height="1387" alt={alt.reader} loading="lazy" />
            <img src={shelf} width="640" height="1387" alt={alt.shelf} loading="lazy" />
            <img src={work} width="640" height="1387" alt={alt.work} loading="lazy" />
          </div>
        </div>
      </section>
    </>
  );
}
