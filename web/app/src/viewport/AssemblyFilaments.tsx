import { type ReactNode, useEffect, useRef, useState } from "react";
import { useFilamentSlotDescriptors } from "../sidebar/filamentOptions";
import { assignSelectedFilament } from "../state/filamentAssignment";

/** White on a dark slot, black on the others (GLCanvas3D.cpp:11723-11724). */
function labelColour(colour: string) {
  const [red, green, blue] = [1, 3, 5].map((start) => Number.parseInt(colour.slice(start, start + 2), 16));
  return 0.299 * red! + 0.587 * green! + 0.114 * blue! < 80 ? "#ffffff" : "#000000";
}

/** `_render_paint_toolbar` (GLCanvas3D.cpp:11602-11763): the filament slots over the assembly view. */
export function AssemblyFilaments({ children }: { children: ReactNode }) {
  const slots = useFilamentSlotDescriptors();
  const strip = useRef<HTMLDivElement>(null);
  const [overflow, setOverflow] = useState(false);
  useEffect(() => {
    const element = strip.current!;
    const observer = new ResizeObserver(() => setOverflow(element.scrollWidth > element.clientWidth));
    observer.observe(element);
    // The row grows with every added slot.
    observer.observe(element.firstElementChild!);
    return () => observer.disconnect();
  }, []);
  const scroll = (left: number) => strip.current?.scrollBy({ left });
  return (
    <div className="assembly-filaments">
      <div className="assembly-filaments-slots" role="toolbar" aria-label="Filaments" ref={strip}>
        <div className="assembly-filaments-row">
          {slots.map(({ slot, type, swatch }) => {
            const colour = swatch?.primary ?? "";
            const [first, ...rest] = type.split(" ");
            return (
              <button
                key={slot}
                type="button"
                aria-label={`Filament ${slot} ${type}`.trim()}
                title={slot <= 9 ? `Shortcut Key ${slot}` : undefined}
                style={{ background: colour, color: labelColour(colour) }}
                onClick={() => assignSelectedFilament(slot)}
              >
                <b>{slot}</b>
                <span>{first}</span>
                <span>{rest.join(" ")}</span>
              </button>
            );
          })}
        </div>
      </div>
      {overflow && (
        <>
          <button
            type="button"
            className="assembly-filaments-arrow left"
            aria-label="Previous filaments"
            onClick={() => scroll(-64)}
          >
            ‹
          </button>
          <button
            type="button"
            className="assembly-filaments-arrow right"
            aria-label="Next filaments"
            onClick={() => scroll(64)}
          >
            ›
          </button>
        </>
      )}
      {children}
    </div>
  );
}
