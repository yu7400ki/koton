import copy from "../copy.json" with { type: "json" };
import images from "../generated/specimens.json" with { type: "json" };
import { plain } from "../lib/svg.ts";

/** The number of columns of the grid for each specimen. The grid has twelve. */
const spans = {
  ruby: 4,
  emphasis: 3,
  spacing: 5,
  mixed: 4,
  warichu: 4,
  notes: 4,
  table: 5,
  columns: 7,
} as const;

const urls = import.meta.glob<string>("../generated/specimens/*.svg", {
  query: "?url",
  import: "default",
  eager: true,
});

export default function Specimens() {
  let filled = 0;
  return (
    <div class="specimens">
      {(Object.keys(spans) as (keyof typeof spans)[]).map((key) => {
        const { name, note, text } = copy.specimens[key];
        const isEdge = filled % 12 !== 0;
        filled += spans[key];
        return (
          <div class={{ spec: true, edge: isEdge }} style={`--w:${spans[key]}`}>
            <h3>{name}</h3>
            <div class="hold">
              {images[key].map(({ name: file, width, height }, index) => (
                <img
                  src={urls[`../generated/specimens/${file}`]!}
                  width={width}
                  height={height}
                  alt={index === 0 ? plain(text) : ""}
                  loading="lazy"
                />
              ))}
            </div>
            <p>{note}</p>
          </div>
        );
      })}
    </div>
  );
}
