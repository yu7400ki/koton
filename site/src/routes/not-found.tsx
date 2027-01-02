import copy from "../copy.json" with { type: "json" };

export default function NotFound() {
  return (
    <section class="missing">
      <h1>{copy.notFound.title}</h1>
      <a href="/">{copy.notFound.link}</a>
    </section>
  );
}
