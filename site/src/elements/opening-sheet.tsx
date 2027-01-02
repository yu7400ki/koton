import { external, memo, signal, type Ctx } from "sobria";

import { loadEngine } from "../lib/browser-engine.ts";
import type { Engine } from "../lib/engine.ts";
import { openingOptions, type Opening } from "../lib/opening.ts";
import controls from "../styles/controls.css" with { type: "css" };
import { svgNode } from "./_parts/svg-node.ts";

interface Props {
  text: string;
  grip: string;
  toggle: string;
  wide: Opening;
  narrow: Opening;
  children?: JSX.Element;
}

const NARROW = "(max-width: 700px), (max-aspect-ratio: 1)";

function subscribe(notify: () => void) {
  const query = matchMedia(NARROW);
  query.addEventListener("change", notify);
  return () => query.removeEventListener("change", notify);
}

/** The opening text with a grip that changes the length of the lines. `children` is shown until the grip is moved. */
export default function OpeningSheet(props: Props, { css }: Ctx) {
  css(controls);
  css`
    .sheet {
      position: absolute;
      inset: 84px var(--pad) 104px;
    }
    .first,
    .live {
      height: 100%;
    }
    .live {
      position: relative;
    }
    .framed {
      --boxes: visible;
    }
    svg.set {
      position: absolute;
      right: 0;
      top: 0;
      height: 100%;
      max-width: 100%;
    }
    .grip {
      position: absolute;
      left: 0;
      right: 0;
      height: 44px;
      margin-top: 8px;
      cursor: ns-resize;
      touch-action: none;
      font-size: var(--small);
    }
    .grip::before {
      content: "";
      position: absolute;
      left: 0;
      right: 0;
      top: 21px;
      height: 2px;
      background: var(--mint);
    }
    .grip span {
      position: absolute;
      left: 0;
      top: 8px;
      background: var(--mint);
      color: var(--deep);
      font-weight: 700;
      padding: 1px 14px;
      border-radius: 14px;
    }
    .toggle {
      position: absolute;
      left: var(--pad);
      bottom: 20px;
      display: inline-flex;
      gap: 10px;
      align-items: center;
      font-size: var(--small);
      cursor: pointer;
    }
    .toggle input {
      accent-color: var(--mint);
      width: 18px;
      height: 18px;
      margin: 0;
    }
  `;
  const isNarrow = external(
    subscribe,
    () => matchMedia(NARROW).matches,
    () => false,
  );
  const opening = () => (isNarrow() ? props.narrow : props.wide);
  const [engine, setEngine] = signal<Engine>();
  const [boxes, setBoxes] = signal(false);
  const [wanted, setWanted] = signal(Infinity);
  const length = memo(() => Math.max(opening().shortest, Math.min(wanted(), opening().longest)));
  const share = () => `${(length() / opening().longest) * 100}%`;
  const image = memo(() => {
    const loaded = engine();
    if (!loaded || wanted() === Infinity) return undefined;
    return svgNode(loaded.set(props.text, openingOptions(opening(), length())));
  });

  const prepare = () => void loadEngine().then(setEngine);
  let sheet: HTMLElement | undefined;
  let from: { y: number; length: number } | undefined;
  const move = (e: PointerEvent) => {
    if (!from || !sheet) return;
    const character = sheet.clientHeight / opening().longest;
    setWanted(Math.max(1, from.length + (e.clientY - from.y) / character));
  };
  const step = (e: KeyboardEvent) => {
    const change = { ArrowUp: -1, ArrowDown: 1 }[e.key];
    if (change === undefined) return;
    e.preventDefault();
    setWanted(length() + change);
  };
  return (
    <div class={{ framed: boxes() }}>
      <div class="sheet" ref={(el) => void (sheet = el)}>
        <div class="first" hidden={image() !== undefined}>
          {props.children}
        </div>
        <div class="live" style={{ height: share() }}>
          {image()}
        </div>
        <div
          class="grip"
          role="slider"
          tabindex="0"
          aria-orientation="vertical"
          aria-label={props.grip}
          aria-valuemin={Math.ceil(opening().shortest)}
          aria-valuemax={opening().longest}
          aria-valuenow={Math.round(length())}
          style={{ top: share() }}
          onPointerEnter={prepare}
          onFocus={prepare}
          onPointerDown={(e) => {
            e.currentTarget.setPointerCapture(e.pointerId);
            from = { y: e.clientY, length: length() };
          }}
          onPointerMove={move}
          onPointerUp={() => (from = undefined)}
          onPointerCancel={() => (from = undefined)}
          onKeyDown={step}
        >
          <span>{props.grip}</span>
        </div>
      </div>
      <label class="toggle">
        <input
          type="checkbox"
          checked={boxes()}
          onChange={(e) => setBoxes(e.currentTarget.checked)}
        />
        <span>{props.toggle}</span>
      </label>
    </div>
  );
}
