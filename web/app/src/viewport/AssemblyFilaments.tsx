import { useEffect, useRef, useState } from "react";
import { activeFilamentNames, assignFilament } from "../state/filamentAssignment";
import { slotColours, swatchStyle } from "../state/filamentColours";
import { useApp } from "../state/store";
import { stringList } from "../sidebar/options";

function luminance(hex: string) {
  const value = hex.replace("#", "");
  if (value.length < 6) return 255;
  const [r, g, b] = [0, 2, 4].map((index) => parseInt(value.slice(index, index + 2), 16));
  return 0.299 * r! + 0.587 * g! + 0.114 * b!;
}

function typeLines(type: string) {
  const [first, ...rest] = type.split(" ");
  return rest.length ? [first, rest.join(" ")] : [type, ""];
}

/** GLCanvas3D::_render_paint_toolbar (GLCanvas3D.cpp:11602-11763): filament slots over the assembly view. */
export function AssemblyFilaments() {
  const assembleView = useApp((state) => state.assembleView);
  const selection = useApp((state) => state.presetSelection);
  const scene = useApp((state) => state.scene);
  const targets = useApp((state) => state.filamentSelection);
  const scroll = useRef<HTMLDivElement>(null);
  const [overflow, setOverflow] = useState(false);
  const names = activeFilamentNames(selection, scene);
  const swatches = slotColours(selection, scene?.settings ?? null, scene?.filamentSlots);
  const types = stringList(scene?.settings?.filament, "filament_type");
  const count = names.length;
  const pick = (slot: number) => {
    if (!assembleView || targets.length === 0 || slot > count) return;
    void assignFilament({ targets }, slot);
  };
  useEffect(() => {
    if (!assembleView) return;
    const check = () => setOverflow((scroll.current?.scrollWidth ?? 0) > (scroll.current?.clientWidth ?? 0));
    check();
    window.addEventListener("resize", check);
    return () => window.removeEventListener("resize", check);
  }, [assembleView]);
  useEffect(() => {
    if (!assembleView) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.ctrlKey || event.altKey || event.metaKey || event.defaultPrevented) return;
      const target = event.target as HTMLElement | null;
      if (target && ["INPUT", "SELECT", "TEXTAREA"].includes(target.tagName)) return;
      if (document.querySelector("dialog[open]")) return;
      const slot = Number(event.key);
      if (Number.isInteger(slot) && slot >= 1 && slot <= 9) pick(slot);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });
  if (!assembleView || count === 0) return null;
  return (
    <div className="assembly-filaments-wrap">
      {overflow && (
        <button
          type="button"
          className="assembly-filaments-arrow"
          onClick={() => scroll.current?.scrollBy({ left: -68 })}
        >
          ‹
        </button>
      )}
      <div className="assembly-filaments" role="toolbar" aria-label="Filaments" ref={scroll}>
        {names.map((name, index) => {
          const slot = index + 1;
          const type = types[index] ?? "PLA";
          const lines = typeLines(type);
          const colours = swatches[index]?.colours ?? [];
          const middle = colours.length
            ? colours[Math.floor(colours.length / 2)]!
            : (swatches[index]?.primary ?? "#888");
          const ink = luminance(middle) < 80 ? "#ffffff" : "#000000";
          return (
            <button
              key={slot}
              type="button"
              aria-label={`Filament ${slot} ${type}`}
              title={slot <= 9 ? `Shortcut Key ${slot}` : name}
              style={{ ...swatchStyle(swatches[index]), color: ink }}
              onClick={() => pick(slot)}
            >
              <b>{slot}</b>
              <span>{lines[0]}</span>
              <span>{lines[1]}</span>
            </button>
          );
        })}
      </div>
      {overflow && (
        <button
          type="button"
          className="assembly-filaments-arrow"
          onClick={() => scroll.current?.scrollBy({ left: 68 })}
        >
          ›
        </button>
      )}
    </div>
  );
}
