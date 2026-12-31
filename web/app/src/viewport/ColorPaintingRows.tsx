import type { SlotColours } from "../state/filamentColours";
import { swatchStyle } from "../state/filamentColours";

export function FilamentsRow({
  identity,
  swatches,
  selected,
  onSelect,
}: {
  identity: number[];
  swatches: SlotColours[];
  selected: number;
  onSelect: (filament: number) => void;
}) {
  return (
    <>
      <div className="paint-label">Filaments</div>
      <div className="paint-filaments" role="group" aria-label="Filaments">
        {identity.map((filament) => (
          <button
            key={filament}
            type="button"
            className="filament-swatch"
            aria-label={`Filament ${filament}`}
            aria-pressed={selected === filament}
            title={`Shortcut Key ${filament}`}
            style={swatchStyle(swatches[filament - 1])}
            onClick={() => onSelect(filament)}
          >
            {filament}
          </button>
        ))}
      </div>
    </>
  );
}

function RemapList({
  used,
  targets,
  swatches,
  open,
  setOpen,
}: {
  used: number[];
  targets: number[];
  swatches: SlotColours[];
  open: number | null;
  setOpen: (filament: number | null) => void;
}) {
  return (
    <ul className="remap-filaments">
      {used.map((filament) => {
        const to = targets[filament - 1];
        return (
          <li key={filament}>
            <button
              type="button"
              className="filament-swatch"
              aria-label={`Filament ${filament}`}
              aria-expanded={open === filament}
              title={to === filament ? undefined : `${filament} >> ${to}`}
              style={swatchStyle(swatches[filament - 1])}
              onClick={() => setOpen(open === filament ? null : filament)}
            >
              {filament}
              {to !== filament && (
                <span className="remap-bubble" style={swatchStyle(swatches[to - 1])} aria-hidden="true" />
              )}
            </button>
          </li>
        );
      })}
    </ul>
  );
}

function RemapTargets({
  identity,
  targets,
  swatches,
  from,
  onPick,
}: {
  identity: number[];
  targets: number[];
  swatches: SlotColours[];
  from: number;
  onPick: (to: number) => void;
}) {
  return (
    <div className="remap-targets" role="group" aria-label="To:">
      <span>To:</span>
      {identity.map((to) => (
        <button
          key={to}
          type="button"
          className="filament-swatch"
          aria-label={`Filament ${to}`}
          aria-pressed={targets[from - 1] === to}
          style={swatchStyle(swatches[to - 1])}
          onClick={() => onPick(to)}
        >
          {to}
        </button>
      ))}
    </div>
  );
}

export function RemapSection({
  used,
  identity,
  targets,
  swatches,
  open,
  setOpen,
  slicing,
  onRemap,
  onReset,
  onPick,
}: {
  used: number[];
  identity: number[];
  targets: number[];
  swatches: SlotColours[];
  open: number | null;
  setOpen: (filament: number | null) => void;
  slicing: boolean;
  onRemap: () => void;
  onReset: () => void;
  onPick: (from: number, to: number) => void;
}) {
  const mapping = targets.some((target, index) => target !== index + 1);
  return (
    <>
      <details aria-label="Remap filaments">
        <summary>Remap filaments</summary>
        <RemapList used={used} targets={targets} swatches={swatches} open={open} setOpen={setOpen} />
        <div className="remap-actions">
          <button type="button" className="button" disabled={!mapping || slicing} onClick={onRemap}>
            Remap
          </button>
          {mapping && (
            <button type="button" className="button" onClick={onReset}>
              Reset
            </button>
          )}
        </div>
      </details>
      {open !== null && (
        <RemapTargets
          identity={identity}
          targets={targets}
          swatches={swatches}
          from={open}
          onPick={(to) => onPick(open, to)}
        />
      )}
    </>
  );
}
