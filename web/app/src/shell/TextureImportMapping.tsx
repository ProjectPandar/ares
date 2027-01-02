import { useEffect, useRef, useState } from "react";
import type { FilamentKind, TexturedMatchState } from "@ares-slicer/wasm";
import { shortHex } from "../state/textureImport";
import { ColourPickerDialog } from "../sidebar/ColourPickerDialog";

const KIND_LABELS: [FilamentKind, string][] = [
  ["existingPhysical", "Project Physical Filaments"],
  ["newPhysical", "New Physical Filaments"],
  ["existingMixed", "Project Mixed Filaments"],
  ["newMixed", "New Mixed Filaments"],
];

function MixedChips({ state, index }: { state: TexturedMatchState; index: number }) {
  const { components, ratios } = state.filaments[index];
  return (
    <span className="ti-mixed-chips">
      {components.map((component, position) => (
        <span className="ti-mixed-part" key={`${component}-${position}`}>
          {position > 0 && <span className="ti-mixed-plus">+</span>}
          <span className="ti-mixed-swatch" style={{ background: state.filaments[component].hex }}>
            {state.filaments[component].number}
          </span>
          <span>{ratios[position]}%</span>
        </span>
      ))}
    </span>
  );
}

export function TextureImportMapping({
  state,
  disabled,
  onSelect,
  onDecompose,
  onAddMaterial,
}: {
  state: TexturedMatchState;
  disabled: boolean;
  onSelect: (clusterIndex: number, filamentIndex: number) => void;
  onDecompose: (clusterIndex: number) => void;
  onAddMaterial: (clusterIndex: number, hex: string) => void;
}) {
  const [popup, setPopup] = useState<number | null>(null);
  const [pickColor, setPickColor] = useState<number | null>(null);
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
  const canAdd = state.filaments.length < 32;
  const isMixed = (index: number) => {
    const kind = state.filaments[index].kind;
    return kind === "existingMixed" || kind === "newMixed";
  };
  return (
    <div className="ti-mapping" ref={root}>
      {state.matches.map((match) => {
        const source = shortHex(match.clusterColor);
        const target = match.filamentIndex;
        const targetHex = target === null ? "#999999" : state.filaments[target].hex;
        const targetMixed = target !== null && isMixed(target);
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
              title={target === null ? "None" : state.filaments[target].name}
              aria-label={`Filament for ${source}`}
              aria-expanded={popup === match.clusterIndex}
              onClick={() => setPopup(popup === match.clusterIndex ? null : match.clusterIndex)}
            >
              {targetMixed ? (
                <MixedChips state={state} index={target} />
              ) : (
                <>
                  <span className="ti-numbered-swatch" style={{ background: targetHex }}>
                    {target === null ? 0 : state.filaments[target].number}
                  </span>
                  <span className="ti-target-name">{target === null ? "None" : state.filaments[target].name}</span>
                </>
              )}
              <span aria-hidden="true">⌄</span>
            </button>
            {popup === match.clusterIndex && (
              <div className="ti-filament-popup" role="dialog" aria-label="Filament Mapping">
                {KIND_LABELS.map(([kind, label]) => {
                  const entries = state.filaments
                    .map((filament, index) => ({ entryKind: filament.kind, index }))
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
                          {isMixed(index) ? (
                            <MixedChips state={state} index={index} />
                          ) : (
                            <>
                              <span className="ti-numbered-swatch" style={{ background: state.filaments[index].hex }}>
                                {state.filaments[index].number}
                              </span>
                              <span>{state.filaments[index].name}</span>
                            </>
                          )}
                        </button>
                      ))}
                    </section>
                  );
                })}
                <div className="ti-popup-actions">
                  <button
                    type="button"
                    className="ti-popup-action"
                    disabled={!canAdd}
                    onClick={() => {
                      setPopup(null);
                      onDecompose(match.clusterIndex);
                    }}
                  >
                    Decompose Color
                  </button>
                  <button
                    type="button"
                    className="ti-popup-action"
                    disabled={!canAdd}
                    title={
                      canAdd ? undefined : "The project supports up to 32 filaments. Extra filaments will be discarded."
                    }
                    onClick={() => {
                      setPopup(null);
                      setPickColor(match.clusterIndex);
                    }}
                  >
                    + Add Material
                  </button>
                </div>
              </div>
            )}
          </div>
        );
      })}
      {pickColor !== null && (
        <ColourPickerDialog
          value={{ primary: "#000000", colours: ["#000000"], gradient: false }}
          allowGradient={false}
          allowAlpha={false}
          onClose={() => setPickColor(null)}
          onResult={({ colours }) => {
            const cluster = pickColor;
            setPickColor(null);
            onAddMaterial(cluster, colours[0].slice(0, 7));
          }}
        />
      )}
    </div>
  );
}
