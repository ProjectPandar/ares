import type { SceneObject } from "@ares-slicer/wasm";
import { useRef, useState } from "react";
import {
  type LayerRangeSelection,
  addLayerRangeAfterCurrent,
  editLayerRangeBound,
  focusLayerRangeEditor,
  removeLayerRange,
} from "../state/layerRanges";
import { useApp } from "../state/store";

function formatNumber(value: number) {
  const text = value.toFixed(4).replace(/\.?0+$/, "");
  return text === "-0" ? "0" : text;
}

const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));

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
  const draftsRef = useRef<Record<string, string>>({});
  const pending = useRef<Promise<void>>(Promise.resolve());
  const remap = useRef(new Map<string, { minZ: number; maxZ: number }>());
  const [error, setError] = useState<string | null>(null);
  const ranges = object.layerConfigRanges ?? [];
  const visible =
    selection.kind === "root"
      ? ranges
      : ranges.filter((range) => range.minZ === selection.min && range.maxZ === selection.max);
  if (visible.length === 0) return null;

  const key = (range: { minZ: number; maxZ: number }, side: "min" | "max") => `${range.minZ}:${range.maxZ}:${side}`;
  const setDraft = (fieldKey: string, text: string | undefined) => {
    if (text === undefined) delete draftsRef.current[fieldKey];
    else draftsRef.current[fieldKey] = text;
    setDrafts({ ...draftsRef.current });
  };
  const enqueue = (task: Promise<void>) => {
    pending.current = pending.current.then(
      () => task,
      () => task,
    );
    return task;
  };
  const commit = async (
    range: { minZ: number; maxZ: number },
    side: "min" | "max",
    text: string,
    dontUpdateUi: boolean,
    fieldKey = key(range, side),
  ) => {
    const plater = useApp.getState().plater;
    if (!plater) return range;
    let value: number;
    try {
      value = await plater.parseLayerRangeBound(text);
    } catch {
      setError("Invalid numeric.");
      setDraft(fieldKey, undefined);
      return range;
    }
    try {
      const next = await editLayerRangeBound(
        object.id,
        { min: range.minZ, max: range.maxZ },
        side,
        value,
        dontUpdateUi,
      );
      if (draftsRef.current[fieldKey] === text) setDraft(fieldKey, undefined);
      return next ? { minZ: next.min, maxZ: next.max } : range;
    } catch (failure) {
      setError(errorText(failure));
      setDraft(fieldKey, undefined);
      return range;
    }
  };
  const startCommit = (
    range: { minZ: number; maxZ: number },
    side: "min" | "max",
    text: string,
    dontUpdateUi: boolean,
  ) => {
    setError(null);
    return enqueue(commit(range, side, text, dontUpdateUi).then(() => undefined));
  };
  const flush = async (range: { minZ: number; maxZ: number }, initial = range) => {
    await pending.current;
    let current = initial;
    for (const side of ["min", "max"] as const) {
      const fieldKey = key(range, side);
      const draft = draftsRef.current[fieldKey];
      const value = side === "min" ? current.minZ : current.maxZ;
      if (draft !== undefined && draft !== formatNumber(value)) {
        current = await commit(current, side, draft, true, fieldKey);
      }
    }
    return current;
  };
  const action = (run: () => Promise<void>) => {
    void (async () => {
      setError(null);
      try {
        await pending.current;
        await run();
      } catch (failure) {
        setError(errorText(failure));
      }
    })();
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
        onChange={(event) => setDraft(fieldKey, event.target.value)}
        onFocus={() => focusLayerRangeEditor(side)}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.preventDefault();
            void startCommit(range, side, event.currentTarget.value, false);
          }
        }}
        onBlur={(event) => {
          const dontUpdateUi = Boolean((event.relatedTarget as HTMLElement | null)?.closest?.("[data-range-button]"));
          void startCommit(range, side, event.currentTarget.value, dontUpdateUi);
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
                onClick={() =>
                  action(async () => {
                    const target = remap.current.get(`${range.minZ}:${range.maxZ}`) ?? range;
                    const current = await flush(range, target);
                    await removeLayerRange(object.id, { min: current.minZ, max: current.maxZ });
                  })
                }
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
                onClick={() =>
                  action(async () => {
                    const target = remap.current.get(`${range.minZ}:${range.maxZ}`) ?? range;
                    const current = await flush(range, target);
                    await addLayerRangeAfterCurrent(object.id, { min: current.minZ, max: current.maxZ });
                  })
                }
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
