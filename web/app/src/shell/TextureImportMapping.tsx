import { useEffect, useRef, useState } from "react";
import type { FilamentKind, TexturedMatchState } from "@ares-slicer/wasm";
import { shortHex, type TextureImportSlot } from "../state/textureImport";

const KIND_LABELS: [FilamentKind, string][] = [
  ["existingPhysical", "Project Physical Filaments"],
  ["newPhysical", "New Physical Filaments"],
  ["existingMixed", "Project Mixed Filaments"],
];

function entryName(kind: FilamentKind, slot: TextureImportSlot) {
  if (kind === "existingMixed") return slot.preset || "Mixed";
  if (kind === "existingPhysical") return slot.preset || "Bambu PLA Basic";
  return "Bambu PLA Basic";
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
  const display = (index: number) => state.displayNumbers[index];
  const nameFor = (index: number) => {
    const kind = state.kinds[index];
    if (kind === "newPhysical") return entryName(kind, { preset: "", colour: "", isMixed: false });
    return entryName(kind, slots[index]);
  };
  return (
    <div className="ti-mapping" ref={root}>
      {state.matches.map((match) => {
        const source = shortHex(match.clusterColor);
        const target = match.filamentIndex;
        const targetHex = target === null ? "#999999" : state.hexes[target];
        return (
          <div className="ti-mapping-row" key={match.clusterIndex} data-cluster={match.clusterIndex}>
            <span className="ti-source-card" title={source}>
              <span className="ti-swatch" style={{ background: source }} />
              <span className="ti-source-hex">{`# ${source.slice(1)}`}</span>
            </span>
            <span className="ti-arrow" aria-hidden="true">
              →
            </span>
            <button
              type="button"
              className="ti-target"
              disabled={disabled}
              title={target === null ? "None" : nameFor(target)}
              aria-label={`Filament for ${source}`}
              aria-expanded={popup === match.clusterIndex}
              onClick={() => setPopup(popup === match.clusterIndex ? null : match.clusterIndex)}
            >
              <span className="ti-numbered-swatch" style={{ background: targetHex }}>
                {target === null ? 0 : display(target)}
              </span>
              <span className="ti-target-name">{target === null ? "None" : nameFor(target)}</span>
              <span aria-hidden="true">⌄</span>
            </button>
            {popup === match.clusterIndex && (
              <div className="ti-filament-popup" role="dialog" aria-label="Filament Mapping">
                {KIND_LABELS.map(([kind, label]) => {
                  const entries = state.kinds
                    .map((entryKind, index) => ({ entryKind, index }))
                    .filter(({ entryKind }) => entryKind === kind);
                  if (!entries.length) return null;
                  return (
                    <section key={kind}>
                      <h3>{label}</h3>
                      {entries.map(({ index }) => (
                        <button
                          type="button"
                          className="ti-popup-row"
                          key={`${kind}-${index}`}
                          onClick={() => {
                            onSelect(match.clusterIndex, index);
                            setPopup(null);
                          }}
                        >
                          <span className="ti-numbered-swatch" style={{ background: state.hexes[index] }}>
                            {display(index)}
                          </span>
                          <span>{nameFor(index)}</span>
                        </button>
                      ))}
                    </section>
                  );
                })}
              </div>
            )}
          </div>
        );
      })}
    </div>
  );
}
