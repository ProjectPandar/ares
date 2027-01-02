import { useEffect, useRef } from "react";
import { slotColours, swatchStyle } from "../state/filamentColours";
import { setPlateImexHeadFilament } from "../state/plates";
import { useApp } from "../state/store";

/**
 * Temporary entry point for `IMEXFilamentPickerPopover.cpp:28-147`: until ghosts can be clicked,
 * the plate mode icon's right-click menu opens one row per routed head (T<n>, the head's filament
 * swatches, the chosen one marked). See docs/architecture/2026-12-31-imex-plate-modes.md.
 */
export function ImexFilamentPicker({
  plate,
  head: headFilter,
  position,
  onClose,
}: {
  plate: number;
  head?: number;
  position: [number, number];
  onClose: () => void;
}) {
  const popover = useRef<HTMLDivElement>(null);
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.presetSelection);
  const heads = useApp((state) => state.plateImex?.headFilaments ?? {});
  const stored = useApp((state) => state.plateImex?.plates[plate]?.headFilamentMap ?? {});
  const colours = slotColours(selection, scene?.settings ?? null, scene?.filamentSlots);
  useEffect(() => {
    const close = (event: Event) => {
      if (event instanceof KeyboardEvent ? event.key === "Escape" : !popover.current?.contains(event.target as Node))
        onClose();
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close);
    };
  }, [onClose]);
  const rows = Object.entries(heads)
    .map(([head, lanes]) => ({ head: Number(head), lanes }))
    .filter(({ head, lanes }) => lanes.length > 0 && (headFilter === undefined || head === headFilter));
  return (
    <div
      ref={popover}
      className="imex-filament-popover"
      role="dialog"
      aria-label="Filaments per head"
      style={{
        left: Math.max(8, Math.min(position[0], window.innerWidth - 220)),
        top: Math.max(8, Math.min(position[1], window.innerHeight - 32 - 44 * rows.length)),
      }}
    >
      {rows.map(({ head, lanes }) => {
        const selected = stored[head] ?? lanes[0];
        return (
          <div key={head} className="imex-filament-row" role="group" aria-label={`T${head + 1}`}>
            <span className="imex-filament-head">T{head + 1}</span>
            <div className="imex-filament-choices">
              {lanes.map((slot) => (
                <button
                  key={slot}
                  type="button"
                  role="radio"
                  aria-checked={slot === selected}
                  aria-label={`T${head + 1} filament ${slot}`}
                  className="imex-filament-option"
                  onClick={() => {
                    void setPlateImexHeadFilament(plate, head, slot);
                    if (headFilter !== undefined) onClose();
                  }}
                >
                  <span className="imex-filament-index" aria-hidden="true">
                    {slot}
                  </span>
                  <span
                    className="filament-swatch imex-filament-swatch"
                    style={swatchStyle(colours[slot - 1])}
                    aria-hidden="true"
                  />
                  {`Filament ${slot}`}
                  {slot === selected && (
                    <span className="imex-filament-check" aria-hidden="true">
                      ✓
                    </span>
                  )}
                </button>
              ))}
            </div>
          </div>
        );
      })}
    </div>
  );
}
