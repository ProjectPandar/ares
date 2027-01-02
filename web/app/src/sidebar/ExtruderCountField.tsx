import { useState } from "react";

export const EXTRUDER_COUNT_TOOLTIP = "Number of extruders of the printer.";
const MAXIMUM_EXTRUDER_NUMBER = 64;

export function ExtruderCountRow({
  values,
  label,
  readOnly,
  rule,
  onCommit,
}: {
  values: Record<string, unknown>;
  label: string;
  readOnly: boolean;
  rule?: { enabled?: boolean; reason?: string };
  onCommit: (next: number, current: number) => void | Promise<void>;
}) {
  const count = Array.isArray(values.nozzle_diameter) ? values.nozzle_diameter.length : 1;
  const [editing, setEditing] = useState<string | null>(null);
  const draft = editing ?? String(count);
  const disabled = readOnly || rule?.enabled === false;
  const reason = rule?.enabled === false ? rule.reason : undefined;
  const commit = () => {
    const parsed = Number(draft);
    setEditing(null);
    if (!Number.isFinite(parsed)) return;
    const next = Math.min(MAXIMUM_EXTRUDER_NUMBER, Math.max(1, Math.round(parsed)));
    if (next !== count) void onCommit(next, count);
  };
  return (
    <div className="option-row" data-option="extruders_count" data-testid="option-extruders_count">
      <span className="option-label" title={EXTRUDER_COUNT_TOOLTIP}>
        {label}
      </span>
      <span className="option-line-fields">
        <input
          className="option-field"
          type="number"
          min={1}
          max={MAXIMUM_EXTRUDER_NUMBER}
          aria-label="extruders_count"
          value={draft}
          disabled={disabled}
          title={reason ? `${reason}\n\n${EXTRUDER_COUNT_TOOLTIP}` : EXTRUDER_COUNT_TOOLTIP}
          onChange={(event) => setEditing(event.target.value)}
          onBlur={commit}
          onKeyDown={(event) => {
            if (event.key === "Enter") event.currentTarget.blur();
            if (event.key === "Escape") {
              setEditing(null);
              event.currentTarget.blur();
            }
          }}
        />
      </span>
    </div>
  );
}
