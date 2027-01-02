import { external, type Ctx } from "sobria";

function subscribe(notify: () => void) {
  addEventListener("scroll", notify, { passive: true });
  return () => removeEventListener("scroll", notify);
}

/** The bar at the top of the page, which has a background after the opening is scrolled past. */
export default function TopBar(props: { children?: JSX.Element }, { css }: Ctx) {
  css`
    div {
      display: flex;
      align-items: center;
      gap: 32px;
      padding: 16px var(--pad);
      transition: background-color 0.2s var(--ease);
    }
    .solid {
      background: var(--navy);
    }
    @media (max-width: 860px) {
      div {
        gap: 16px;
      }
    }
    @media (prefers-reduced-motion: reduce) {
      div {
        transition: none;
      }
    }
  `;
  const isPast = external(
    subscribe,
    () => scrollY > innerHeight - 90,
    () => false,
  );
  return <div class={{ solid: isPast() }}>{props.children}</div>;
}
