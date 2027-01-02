import { useEffect, useRef, useState } from "react";
import type { TexturedMatchState, TextureAutoMixMode } from "@ares-slicer/wasm";
import { slicer } from "../state/slicer";
import { TextureImportMapping } from "./TextureImportMapping";

const autoMixLabel = (mode: TextureAutoMixMode) =>
  mode === "cmyw" ? "One-click CMYW auto-mix" : "One-click RYBW auto-mix";

function ResetIcon() {
  return (
    <svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true">
      <path
        d="M14.5 9a5.5 5.5 0 1 1-1.8-4.05"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
      />
      <path d="M13.2 1.9v3.4H9.8" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  );
}

export function TextureImportMappingPanel({
  handleId,
  state,
  disabled,
  autoMerge,
  onAutoMerge,
  onMatchState,
  onError,
  onSelect,
  onDecompose,
}: {
  handleId: number;
  state: TexturedMatchState;
  disabled: boolean;
  autoMerge: boolean;
  onAutoMerge: (checked: boolean) => void;
  onMatchState: (state: TexturedMatchState) => void;
  onError: (error: unknown) => void;
  onSelect: (clusterIndex: number, filamentIndex: number) => void;
  onDecompose: (clusterIndex: number) => void;
}) {
  const [mixOpen, setMixOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!mixOpen) return;
    const close = (event: PointerEvent) => {
      if (!menuRef.current?.contains(event.target as Node)) setMixOpen(false);
    };
    document.addEventListener("pointerdown", close);
    return () => document.removeEventListener("pointerdown", close);
  }, [mixOpen]);
  const label = autoMixLabel(state.autoMixMode);
  const apply = (next: Promise<TexturedMatchState>) => {
    void next.then(onMatchState, onError);
  };
  const autoMix = (mode: TextureAutoMixMode) => apply(slicer.textureImport.autoMix(handleId, mode));
  const reset = () => apply(slicer.textureImport.resetAutoMix(handleId, autoMerge));
  const addMaterial = (cluster: number, hex: string) => apply(slicer.textureImport.addMaterial(handleId, cluster, hex));
  return (
    <div className="ti-mapping-section">
      <div className="ti-mapping-header">
        <h2>Filament Mapping</h2>
        {state.autoMixApplied && (
          <button
            type="button"
            className="ti-mix-reset"
            aria-label="Reset filament mapping to the state before one-click mixing"
            title="Reset filament mapping to the state before one-click mixing"
            disabled={disabled}
            onClick={reset}
          >
            <ResetIcon />
          </button>
        )}
        <span className="ti-mapping-spacer" />
        <div className="ti-automix" ref={menuRef}>
          <button
            type="button"
            className="button ti-automix-button"
            disabled={disabled}
            title="Choose the one-click auto-mix mode for texture color import"
            aria-haspopup="menu"
            aria-expanded={mixOpen}
            onClick={() => setMixOpen((open) => !open)}
          >
            {label}
            <span aria-hidden="true">⌄</span>
          </button>
          {mixOpen && (
            <div className="ti-automix-menu" role="menu" aria-label="Auto-mix">
              {(["cmyw", "rybw"] as const).map((mode) => (
                <button
                  type="button"
                  key={mode}
                  role="menuitemradio"
                  aria-checked={state.autoMixMode === mode}
                  className={`ti-automix-row ${state.autoMixMode === mode ? "selected" : ""}`}
                  onClick={() => {
                    setMixOpen(false);
                    autoMix(mode);
                  }}
                >
                  {autoMixLabel(mode)}
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
      <label className="check ti-auto-merge">
        <input
          type="checkbox"
          checked={autoMerge}
          disabled={disabled}
          title="Automatically merge identical filaments into existing filaments in the project"
          onChange={(event) => onAutoMerge(event.target.checked)}
        />
        <span>Auto-merge same filament</span>
      </label>
      <TextureImportMapping
        state={state}
        disabled={disabled}
        onSelect={onSelect}
        onDecompose={onDecompose}
        onAddMaterial={addMaterial}
      />
    </div>
  );
}
