import { type CSSProperties, useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";

/** `MIN_COMPONENT_RATIO` (MixedFilamentDialog.cpp:56). */
const MIN_RATIO = 10;

export interface PhysicalFilament {
  /** 1-based. */
  slot: number;
  name: string;
  swatch: CSSProperties;
}

/**
 * `commit_ratio_editor` (MixedFilamentDialog.cpp:575-605) and `apply_manual_ratio` (:349-376): a whole
 * percentage with a trailing "%" removed, clamped to 10..90. Anything else keeps the current ratio.
 */
function typedRatio(text: string, ratio: number) {
  const value = text.trim();
  const digits = value.endsWith("%") ? value.slice(0, -1) : value;
  if (!/^[+-]?\d+$/.test(digits)) return ratio;
  return Math.min(Math.max(Number(digits), MIN_RATIO), 100 - MIN_RATIO);
}

/**
 * "Add Mixed Filament" (MixedFilamentDialog.cpp) with two components: it opens on filaments 1 and 2 at 50/50
 * (:143-157), and each choice omits the filament the other holds (`rebuild_all_combos`, :1287-1340).
 */
export function MixedFilamentDialog({
  physical,
  onAdd,
  onClose,
}: {
  physical: PhysicalFilament[];
  onAdd: (components: [number, number], ratios: [number, number]) => void;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [components, setComponents] = useState<[number, number]>([1, 2]);
  const [ratio, setRatio] = useState(50);
  const [draft, setDraft] = useState("50");
  useEffect(() => dialog.current!.showModal(), []);
  const commit = () => {
    const value = typedRatio(draft, ratio);
    setRatio(value);
    setDraft(String(value));
    return value;
  };
  const choose = (row: 0 | 1, slot: number) =>
    setComponents((current) => (row === 0 ? [slot, current[1]] : [current[0], slot]));
  const swatch = (slot: number) => physical.find((filament) => filament.slot === slot)?.swatch;
  return (
    <dialog ref={dialog} className="dialog" aria-labelledby="mixed-filament-title" onClose={onClose}>
      <DialogHeader
        id="mixed-filament-title"
        title="Add Mixed Filament"
        description={`${components[0]} ${ratio}% + ${components[1]} ${100 - ratio}%`}
        close={() => dialog.current!.close()}
      />
      <div className="dialog-body mixed-filament-form">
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
                onChange={(event) => setDraft(event.target.value)}
                onBlur={commit}
                onKeyDown={(event) => event.key === "Enter" && commit()}
              />
            ) : (
              <span className="mixed-filament-ratio">{`${100 - ratio}%`}</span>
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
            const value = commit();
            onAdd(components, [value, 100 - value]);
            dialog.current!.close();
          }}
        >
          OK
        </button>
      </footer>
    </dialog>
  );
}
