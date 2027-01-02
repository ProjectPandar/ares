import { type CSSProperties, useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { type SlotColours, swatchStyle } from "../state/filamentColours";

/** `MIN_COMPONENT_RATIO` (MixedFilamentDialog.cpp:56). */
const MIN_RATIO = 10;

export interface PhysicalFilament {
  /** 1-based. */
  slot: number;
  name: string;
  swatch: CSSProperties;
}

export interface MixedRecipe {
  components: [number, number];
  ratios: [number, number];
}

/**
 * `commit_ratio_editor` (MixedFilamentDialog.cpp:575-605) and `apply_manual_ratio` (:349-376): a whole
 * percentage with a trailing "%" removed, clamped to 10..90. Anything else keeps the current ratios.
 */
function typedRatios(text: string): [number, number] | undefined {
  const value = text.trim();
  const digits = value.endsWith("%") ? value.slice(0, -1) : value;
  if (!/^[+-]?\d+$/.test(digits)) return undefined;
  const ratio = Math.min(Math.max(Number(digits), MIN_RATIO), 100 - MIN_RATIO);
  return [ratio, 100 - ratio];
}

/**
 * MixedFilamentDialog with two components, each choice omitting the filament the other holds (`rebuild_all_combos`,
 * :1287-1340). "Add Mixed Filament" opens on filaments 1 and 2 at 50/50 (:143-157), "Edit Mixed Filament" on the
 * slot's recipe (:170-193). OK returns the recipe as shown: only a typed ratio is clamped.
 */
export function MixedFilamentDialog({
  title,
  physical,
  initial = { components: [1, 2], ratios: [50, 50] },
  preview,
  onOk,
  onClose,
}: {
  title: "Add Mixed Filament" | "Edit Mixed Filament";
  physical: PhysicalFilament[];
  initial?: MixedRecipe;
  preview?: SlotColours;
  onOk: (recipe: MixedRecipe) => void;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [components, setComponents] = useState(initial.components);
  const [ratios, setRatios] = useState(initial.ratios);
  const [draft, setDraft] = useState(String(initial.ratios[0]));
  const [typed, setTyped] = useState(false);
  useEffect(() => dialog.current!.showModal(), []);
  const commit = () => {
    if (!typed) return ratios;
    const next = typedRatios(draft) ?? ratios;
    setRatios(next);
    setDraft(String(next[0]));
    setTyped(false);
    return next;
  };
  const choose = (row: 0 | 1, slot: number) =>
    setComponents((current) => (row === 0 ? [slot, current[1]] : [current[0], slot]));
  const swatch = (slot: number) => physical.find((filament) => filament.slot === slot)?.swatch;
  return (
    <dialog ref={dialog} className="dialog" aria-labelledby="mixed-filament-title" onClose={onClose}>
      <DialogHeader
        id="mixed-filament-title"
        title={title}
        description={`${components[0]} ${ratios[0]}% + ${components[1]} ${ratios[1]}%`}
        close={() => dialog.current!.close()}
      />
      <div className="dialog-body mixed-filament-form">
        {preview && (
          <div className="mixed-filament-preview" data-testid="mixed-filament-preview" aria-hidden="true">
            <span className="mixed-filament-preview-swatch" style={swatchStyle(preview)} />
          </div>
        )}
        {([0, 1] as const).map((row) => (
          <div className="filament-row" key={row}>
            <span className="filament-swatch" style={swatch(components[row])}>
              {components[row]}
            </span>
            <select
              aria-label={`Filament ${row + 1}`}
              value={components[row]}
              onChange={(event) => choose(row, Number(event.target.value))}
            >
              {physical
                .filter(({ slot }) => slot !== components[1 - row])
                .map(({ slot, name }) => (
                  <option key={slot} value={slot}>{`${slot} ${name}`}</option>
                ))}
            </select>
            {row === 0 ? (
              <input
                aria-label="Filament 1 ratio"
                className="mixed-filament-ratio"
                value={draft}
                onChange={(event) => {
                  setDraft(event.target.value);
                  setTyped(true);
                }}
                onBlur={commit}
                onKeyDown={(event) => event.key === "Enter" && commit()}
              />
            ) : (
              <span className="mixed-filament-ratio">{`${ratios[1]}%`}</span>
            )}
          </div>
        ))}
      </div>
      <footer className="dialog-footer">
        <button className="button" onClick={() => dialog.current!.close()}>
          Cancel
        </button>
        <button
          className="button primary"
          onClick={() => {
            onOk({ components, ratios: commit() });
            dialog.current!.close();
          }}
        >
          OK
        </button>
      </footer>
    </dialog>
  );
}
