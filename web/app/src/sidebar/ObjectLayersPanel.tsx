import type { SceneObject } from "@ares-slicer/wasm";
import { useState } from "react";
import {
  type LayerRangeSelection,
  addLayerRangeAfterCurrent,
  editLayerRangeBound,
  focusLayerRangeEditor,
  removeLayerRange,
} from "../state/layerRanges";
import { useApp } from "../state/store";

const EPSILON = 1e-4;

function formatNumber(value: number) {
  const text = value.toFixed(4).replace(/\.?0+$/, "");
  return text === "-0" ? "0" : text;
}

function changedRange(
  range: { min: number; max: number },
  side: "min" | "max",
  value: number,
): { min: number; max: number } | null {
  if (side === "min") {
    if (Math.abs(value - range.min) < EPSILON) return null;
    return { min: value, max: value < range.max ? range.max : value + 0.5 };
  }
  if (Math.abs(value - range.max) < EPSILON || range.min > value) return null;
  return { min: range.min, max: value };
}

export function ObjectLayersPanel() {
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.layerRangeSelection);
  const object = selection ? scene?.objects.find((item) => item.id === selection.object) : undefined;
  if (!selection || !object) return null;
  const selectionKey =
    selection.kind === "root" ? `${selection.object}:root` : `${selection.object}:${selection.min}:${selection.max}`;
  return <ObjectLayersContent key={selectionKey} object={object} selection={selection} />;
}

function ObjectLayersContent({ object, selection }: { object: SceneObject; selection: LayerRangeSelection }) {
  const slicing = useApp((state) => state.slice.status === "slicing");
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [error, setError] = useState<string | null>(null);
  const ranges = object.layerConfigRanges ?? [];
  const visible =
    selection.kind === "root"
      ? ranges
      : ranges.filter((range) => range.minZ === selection.min && range.maxZ === selection.max);
  if (visible.length === 0) return null;

  const key = (range: { minZ: number; maxZ: number }, side: "min" | "max") => `${range.minZ}:${range.maxZ}:${side}`;
  const clearDraft = (fieldKey: string) =>
    setDrafts((current) => {
      const next = { ...current };
      delete next[fieldKey];
      return next;
    });
  const commit = async (
    range: { minZ: number; maxZ: number },
    side: "min" | "max",
    text: string,
    dontUpdateUi: boolean,
  ) => {
    const fieldKey = key(range, side);
    const plater = useApp.getState().plater;
    if (!plater) return range;
    let value: number;
    try {
      value = await plater.parseLayerRangeBound(text);
    } catch {
      setError("Invalid numeric.");
      clearDraft(fieldKey);
      return range;
    }
    setError(null);
    const next = changedRange({ min: range.minZ, max: range.maxZ }, side, value);
    if (next) await editLayerRangeBound(object.id, { min: range.minZ, max: range.maxZ }, side, value, dontUpdateUi);
    clearDraft(fieldKey);
    return next ? { minZ: next.min, maxZ: next.max } : range;
  };
  const flush = async (range: { minZ: number; maxZ: number }) => {
    let current = range;
    for (const side of ["min", "max"] as const) {
      const fieldKey = key(range, side);
      const draft = drafts[fieldKey];
      if (draft !== undefined && draft !== formatNumber(side === "min" ? range.minZ : range.maxZ)) {
        current = await commit(current, side, draft, true);
      }
    }
    return current;
  };
  const field = (range: { minZ: number; maxZ: number }, side: "min" | "max") => {
    const fieldKey = key(range, side);
    const original = formatNumber(side === "min" ? range.minZ : range.maxZ);
    const draft = drafts[fieldKey];
    return (
      <input
        className="object-layer-input"
        aria-label={side === "min" ? "Min Z" : "Max Z"}
        data-testid={side === "min" ? "range-min" : "range-max"}
        inputMode="decimal"
        value={draft ?? original}
        disabled={slicing}
        onChange={(event) => setDrafts((previous) => ({ ...previous, [fieldKey]: event.target.value }))}
        onFocus={() => focusLayerRangeEditor(side)}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.preventDefault();
            const text = event.currentTarget.value;
            void commit(range, side, text, false).catch(() => undefined);
          }
        }}
        onBlur={(event) => {
          if ((event.relatedTarget as HTMLElement | null)?.closest?.("[data-range-button]")) return;
          const text = event.currentTarget.value;
          void commit(range, side, text, false).catch(() => undefined);
        }}
      />
    );
  };
  return (
    <div className="object-layers" data-testid="object-layers-panel" aria-label="Height ranges">
      {error && (
        <div className="object-layers-error" role="alert">
          {error}
        </div>
      )}
      {visible.map((range) => (
        <div
          key={`${range.minZ}:${range.maxZ}`}
          className="object-layer-row"
          data-testid="object-layer-row"
          data-range={`${range.minZ}:${range.maxZ}`}
        >
          <span className="object-layer-title">Range</span>
          {field(range, "min")}
          <span className="object-layer-separator">-</span>
          {field(range, "max")}
          <span className="object-layer-unit">mm</span>
          {selection.kind === "root" && (
            <span className="object-layer-buttons">
              <button
                type="button"
                className="object-layer-button"
                data-range-button
                data-testid="range-remove"
                aria-label="Remove height range"
                title="Remove height range"
                disabled={slicing}
                onClick={() => {
                  void (async () => {
                    const current = await flush(range);
                    if (current.minZ !== range.minZ || current.maxZ !== range.maxZ) {
                      await removeLayerRange(object.id, { min: current.minZ, max: current.maxZ });
                    } else {
                      await removeLayerRange(object.id, { min: range.minZ, max: range.maxZ });
                    }
                  })();
                }}
              >
                −
              </button>
              <button
                type="button"
                className="object-layer-button"
                data-range-button
                data-testid="range-add"
                aria-label="Add height range"
                title="Add height range"
                disabled={slicing}
                onClick={() => {
                  void (async () => {
                    const current = await flush(range);
                    await addLayerRangeAfterCurrent(object.id, { min: current.minZ, max: current.maxZ });
                  })();
                }}
              >
                +
              </button>
            </span>
          )}
        </div>
      ))}
    </div>
  );
}
