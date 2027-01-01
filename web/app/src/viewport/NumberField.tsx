import { useState } from "react";

/** BBLInputDouble-style number field: local text while focused, two decimals otherwise, writes on edits. */
export function NumberField({
  label,
  value,
  min,
  max,
  step,
  disabled,
  unit,
  onChange,
  onEditEnd,
}: {
  label: string;
  value: number;
  min?: number;
  max?: number;
  step: number;
  disabled?: boolean;
  unit?: string;
  onChange: (value: number) => void;
  onEditEnd?: () => void;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const formatted = Number.isFinite(value) ? value.toFixed(2) : "";
  // What is being typed stays until Enter or blur, even when an earlier edit's reply arrives.
  const shown = draft ?? formatted;
  return (
    <label className="cut-field">
      <span>{label}</span>
      <input
        type="number"
        className="option-field"
        aria-label={label}
        min={min}
        max={max}
        step={step}
        value={shown}
        disabled={disabled}
        onFocus={(event) => {
          setDraft(formatted);
          event.currentTarget.select();
        }}
        onBlur={() => {
          setDraft(null);
          onEditEnd?.();
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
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
