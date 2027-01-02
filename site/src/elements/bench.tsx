import { effect, memo, signal, type Ctx } from "sobria";

import { loadEngine, loadWholeFont } from "../lib/browser-engine.ts";
import type { Engine } from "../lib/engine.ts";
import controls from "../styles/controls.css" with { type: "css" };
import sheet from "../styles/bench.css" with { type: "css" };
import { svgNode } from "./_parts/svg-node.ts";

export const load = "visible";

interface Words {
  label: string;
  marks: string;
  samples: { name: string; text: string }[];
  vertical: string;
  horizontal: string;
  size: string;
  line: string;
  pages: string;
  prev: string;
  next: string;
}

/** Sets the text that is typed in, page by page. `children` is the heading. */
export default function Bench(
  props: { words: Words; children?: JSX.Element },
  { css, onMount }: Ctx,
) {
  css(controls);
  css(sheet);
  const [engine, setEngine] = signal<Engine>();
  const [text, setText] = signal(props.words.samples[0]?.text ?? "");
  const [sample, setSample] = signal(0);
  const [vertical, setVertical] = signal(true);
  const [size, setSize] = signal(26);
  const [line, setLine] = signal(1.8);
  const [wanted, setWanted] = signal(0);
  const [space, setSpace] = signal({ width: 0, height: 0 });
  onMount(() => void loadEngine().then(setEngine));

  const page = memo(() => {
    const loaded = engine();
    const { width, height } = space();
    if (!loaded || width === 0) return undefined;
    const set = (index: number) =>
      loaded.set(text(), {
        width,
        height,
        size: size(),
        line: line(),
        vertical: vertical(),
        notes: true,
        page: index,
      });
    const first = set(wanted());
    const index = Math.max(0, Math.min(wanted(), first.pages - 1));
    return { index, result: index === wanted() ? first : set(index) };
  });
  effect(
    () => (page()?.result.missing ?? "") !== "",
    (isMissing) => {
      if (isMissing) void loadWholeFont().then(setEngine);
    },
  );
  const index = () => page()?.index ?? 0;
  const total = () => Math.max(1, page()?.result.pages ?? 1);
  const count = () =>
    props.words.pages.replace("{n}", `${index() + 1}`).replace("{total}", `${total()}`);

  return (
    <div class="bench">
      <div class="tools">
        {props.children}
        <div class="seg" role="radiogroup">
          {props.words.samples.map(({ name, text: value }, n) => (
            <label>
              <input
                type="radio"
                name="sample"
                checked={sample() === n}
                onChange={() => {
                  setSample(n);
                  setText(value);
                  setWanted(0);
                }}
              />
              <span>{name}</span>
            </label>
          ))}
        </div>
        <textarea
          aria-label={props.words.label}
          spellcheck="false"
          value={text()}
          onInput={(e) => setText(e.currentTarget.value)}
        />
        <p class="marks">{props.words.marks}</p>
        <div class="seg" role="radiogroup">
          <label>
            <input
              type="radio"
              name="mode"
              checked={vertical()}
              onChange={() => setVertical(true)}
            />
            <span>{props.words.vertical}</span>
          </label>
          <label>
            <input
              type="radio"
              name="mode"
              checked={!vertical()}
              onChange={() => setVertical(false)}
            />
            <span>{props.words.horizontal}</span>
          </label>
        </div>
        <div class="ranges">
          <label for="size">{props.words.size}</label>
          <input
            type="range"
            id="size"
            min="16"
            max="44"
            value={size()}
            onInput={(e) => setSize(e.currentTarget.valueAsNumber)}
          />
          <label for="line">{props.words.line}</label>
          <input
            type="range"
            id="line"
            min="1.5"
            max="2.4"
            step="0.05"
            value={line()}
            onInput={(e) => setLine(e.currentTarget.valueAsNumber)}
          />
        </div>
      </div>
      <div>
        <div class="stage">
          <div
            class="hold"
            ref={(el) => {
              const observer = new ResizeObserver(() =>
                setSpace({ width: el.clientWidth, height: el.clientHeight }),
              );
              observer.observe(el);
              return () => observer.disconnect();
            }}
          >
            {page() && svgNode(page()!.result, `width="${page()!.result.width}"`)}
          </div>
        </div>
        <div class="turn">
          <button
            type="button"
            disabled={index() >= total() - 1}
            onClick={() => setWanted(index() + 1)}
          >
            {props.words.next}
          </button>
          <span aria-live="polite">{count()}</span>
          <button type="button" disabled={index() < 1} onClick={() => setWanted(index() - 1)}>
            {props.words.prev}
          </button>
        </div>
      </div>
    </div>
  );
}
