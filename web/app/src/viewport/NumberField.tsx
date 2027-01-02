import { useState } from "react";

/** BBLInputDouble-style number field: local text while focused, two decimals otherwise, writes on edits. */
export function NumberField({
  label,
  value,
  min,
  max,
  step,
  decimals = 2,
  disabled,
  unit,
  ariaLabel,
  hideLabel = false,
  wrapperClass,
  onChange,
  onEditEnd,
}: {
  label: string;
  value: number;
  min?: number;
  max?: number;
  step: number;
  decimals?: number;
  disabled?: boolean;
  unit?: string;
  ariaLabel?: string;
  hideLabel?: boolean;
  wrapperClass?: string;
  onChange: (value: number) => void;
  onEditEnd?: () => void;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const formatted = Number.isFinite(value) ? value.toFixed(decimals) : "";
  const shown = draft ?? formatted;
  return (
    <label className={wrapperClass ? `cut-field ${wrapperClass}` : "cut-field"}>
      {!hideLabel && <span>{label}</span>}
      <input
        type="number"
        className="option-field"
        aria-label={ariaLabel ?? label}
        min={min}
        max={max}
        step={step}
        value={shown}
        disabled={disabled}
        onFocus={(event) => {
          setDraft(formatted);
          event.currentTarget.select();
        }}
        onKeyDown={(event) => {
          // What is being typed stays until Enter or blur, as in ImGui's active input.
          if (event.key === "Enter") event.currentTarget.blur();
        }}
        onBlur={() => {
          setDraft(null);
          onEditEnd?.();
        }}
        onChange={(event) => {
          const text = event.target.value;
          setDraft(text);
          if (text.trim() === "") return;
          const next = Number(text);
          if (Number.isFinite(next) && text !== formatted) onChange(next);
        }}
      />
      {unit && <span className="cut-unit">{unit}</span>}
    </label>
  );
}
