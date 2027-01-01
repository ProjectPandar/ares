import { useEffect, useRef, useState } from "react";
import type { TexturedMatchState } from "@ares-slicer/wasm";
import { shortHex, type TextureImportSlot } from "../state/textureImport";

function hexRgb(hex: string): string {
  return hex.startsWith("#") ? hex : `#${hex}`;
}

export function TextureImportMapping({
  state,
  slots,
  disabled,
  onSelect,
}: {
  state: TexturedMatchState;
  slots: readonly TextureImportSlot[];
  disabled: boolean;
  onSelect: (clusterIndex: number, filamentIndex: number) => void;
}) {
  const [popup, setPopup] = useState<number | null>(null);
  const root = useRef<HTMLDivElement>(null);
  const physical = slots.filter((slot) => !slot.isMixed);
  const mixed = slots.filter((slot) => slot.isMixed);
  const newPhysical = state.colors.map((_, index) => index).filter((index) => index >= state.existingCount);
  useEffect(() => {
    if (popup === null) return;
    const close = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setPopup(null);
    };
    const key = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        setPopup(null);
      }
    };
    document.addEventListener("pointerdown", close);
    window.addEventListener("keydown", key, true);
    return () => {
      document.removeEventListener("pointerdown", close);
      window.removeEventListener("keydown", key, true);
    };
  }, [popup]);

  return (
    <div className="ti-mapping" ref={root}>
      {state.matches.map((match) => {
        const source = shortHex(match.clusterColor);
        const target = match.filamentIndex;
        const targetHex = target === null ? "#999999" : (state.hexes[target] ?? "#999999");
        const targetName =
          target === null
            ? "No filament"
            : target < state.existingCount
              ? (physical[target]?.preset ?? "Bambu PLA Basic")
              : "Bambu PLA Basic";
        return (
          <div className="ti-mapping-row" key={match.clusterIndex} data-cluster={match.clusterIndex}>
            <span className="ti-source-card" title={source}>
              <span className="ti-swatch" style={{ background: hexRgb(source) }} />
              <span className="ti-source-hex">{`# ${source.slice(1)}`}</span>
            </span>
            <span className="ti-arrow" aria-hidden="true">
              →
            </span>
            <button
              type="button"
              className="ti-target"
              disabled={disabled}
              title={targetName}
              aria-label={`Filament for ${source}`}
              aria-expanded={popup === match.clusterIndex}
              onClick={() => setPopup(popup === match.clusterIndex ? null : match.clusterIndex)}
            >
              <span className="ti-numbered-swatch" style={{ background: hexRgb(targetHex) }}>
                {(target ?? 0) + 1}
              </span>
              <span className="ti-target-name">{targetName}</span>
              <span aria-hidden="true">⌄</span>
            </button>
            {popup === match.clusterIndex && (
              <div className="ti-filament-popup" role="dialog" aria-label="Select filament">
                {physical.length > 0 && (
                  <section>
                    <h3>Project Physical Filaments</h3>
                    {physical.map((slot, index) => (
                      <button
                        type="button"
                        className="ti-popup-row"
                        key={`physical-${index}`}
                        onClick={() => {
                          onSelect(match.clusterIndex, index);
                          setPopup(null);
                        }}
                      >
                        <span className="ti-numbered-swatch" style={{ background: hexRgb(slot.colour) }}>
                          {index + 1}
                        </span>
                        <span>{slot.preset || "Bambu PLA Basic"}</span>
                      </button>
                    ))}
                  </section>
                )}
                {newPhysical.length > 0 && (
                  <section>
                    <h3>New Physical Filaments</h3>
                    {newPhysical.map((index) => (
                      <button
                        type="button"
                        className="ti-popup-row"
                        key={`new-${index}`}
                        onClick={() => {
                          onSelect(match.clusterIndex, index);
                          setPopup(null);
                        }}
                      >
                        <span
                          className="ti-numbered-swatch"
                          style={{ background: hexRgb(state.hexes[index] ?? "#999999") }}
                        >
                          {index + 1}
                        </span>
                        <span>Bambu PLA Basic</span>
                      </button>
                    ))}
                  </section>
                )}
                {mixed.length > 0 && (
                  <section>
                    <h3>Project Mixed Filaments</h3>
                    {mixed.map((slot, index) => (
                      <button type="button" className="ti-popup-row" key={`mixed-${index}`} disabled>
                        <span className="ti-numbered-swatch" style={{ background: hexRgb(slot.colour) }} />
                        <span>{slot.preset || "Mixed"}</span>
                      </button>
                    ))}
                  </section>
                )}
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}
