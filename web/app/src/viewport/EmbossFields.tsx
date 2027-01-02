import type { TextHorizontalAlign, TextFontProp, TextFontMetadata, TextVerticalAlign } from "@ares-slicer/wasm";
import { useState } from "react";

export interface NumberFieldProps {
  label: string;
  value: number | null;
  min: number;
  max: number;
  step?: number;
  integer?: boolean;
  unit?: string;
  disabled?: boolean;
  onCommit: (value: number | null) => void;
}

/** A number committed on Enter or blur (`Field.cpp` TextCtrl/SpinCtrl); empty keeps the value. */
export function CommitNumberField({
  label,
  value,
  min,
  max,
  step,
  integer,
  unit,
  disabled,
  onCommit,
}: NumberFieldProps) {
  const shown = value === null ? "" : String(value);
  const [draft, setDraft] = useState<{ shown: string; text: string } | null>(null);
  const text = draft?.shown === shown ? draft.text : shown;
  const commit = () => {
    if (!draft) return;
    const raw = draft.text.trim();
    setDraft(null);
    if (raw === "") {
      if (value !== null) onCommit(null);
      return;
    }
    const parsed = Number(raw);
    if (!Number.isFinite(parsed)) return;
    let next = Math.min(max, Math.max(min, parsed));
    if (integer) next = Math.round(next);
    if (value === null || Math.abs(next - value) > 1e-9) onCommit(next);
  };
  return (
    <label className="emboss-field">
      <span>{label}</span>
      <input
        className="option-field"
        aria-label={label}
        type="text"
        inputMode="decimal"
        value={text}
        disabled={disabled}
        step={step}
        onChange={(event) => setDraft({ shown, text: event.target.value })}
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.preventDefault();
            commit();
            event.currentTarget.blur();
          }
        }}
      />
      {unit && <span className="emboss-unit">{unit}</span>}
    </label>
  );
}

const HORIZONTAL: [TextHorizontalAlign, string][] = [
  ["left", "Left"],
  ["center", "Center"],
  ["right", "Right"],
];
const VERTICAL: [TextVerticalAlign, string][] = [
  ["top", "Top"],
  ["center", "Middle"],
  ["bottom", "Bottom"],
];

function AlignmentButtons({
  align,
  disabled,
  onChange,
}: {
  align: TextFontProp["align"];
  disabled: boolean;
  onChange: (align: TextFontProp["align"]) => void;
}) {
  return (
    <div className="emboss-align" role="group" aria-label="Alignment">
      <div className="emboss-align-row" role="group" aria-label="Horizontal alignment">
        {HORIZONTAL.map(([value, label]) => (
          <button
            key={value}
            type="button"
            className="button emboss-align-button"
            aria-pressed={align[0] === value}
            disabled={disabled}
            onClick={() => onChange([value, align[1]])}
          >
            {label}
          </button>
        ))}
      </div>
      <div className="emboss-align-row" role="group" aria-label="Vertical alignment">
        {VERTICAL.map(([value, label]) => (
          <button
            key={value}
            type="button"
            className="button emboss-align-button"
            aria-pressed={align[1] === value}
            disabled={disabled}
            onClick={() => onChange([align[0], value])}
          >
            {label}
          </button>
        ))}
      </div>
    </div>
  );
}

/** The fields below "Advanced" (`GLGizmoEmboss::draw_advanced`). */
export function EmbossAdvancedFields({
  prop,
  metadata,
  multiline,
  disabled,
  onChange,
}: {
  prop: TextFontProp;
  metadata: TextFontMetadata | null;
  multiline: boolean;
  disabled: boolean;
  onChange: (change: Partial<TextFontProp>) => void;
}) {
  const collectionCount = metadata?.collectionCount ?? 1;
  return (
    <div className="emboss-advanced-fields">
      <CommitNumberField
        label="Char gap"
        value={prop.charGap}
        min={-20000}
        max={20000}
        integer
        unit="points"
        disabled={disabled}
        onCommit={(value) => onChange({ charGap: value })}
      />
      <CommitNumberField
        label="Line gap"
        value={prop.lineGap}
        min={-20000}
        max={20000}
        integer
        unit="points"
        disabled={disabled || !multiline}
        onCommit={(value) => onChange({ lineGap: value })}
      />
      <CommitNumberField
        label="Boldness"
        value={prop.boldness}
        min={-5e5}
        max={5e5}
        step={0.05}
        unit="points"
        disabled={disabled}
        onCommit={(value) => onChange({ boldness: value })}
      />
      <CommitNumberField
        label="Skew ratio"
        value={prop.skew}
        min={-100}
        max={100}
        step={0.05}
        disabled={disabled}
        onCommit={(value) => onChange({ skew: value })}
      />
      <div className="emboss-field emboss-align-field">
        <span>Alignment</span>
        <AlignmentButtons align={prop.align} disabled={disabled} onChange={(align) => onChange({ align })} />
      </div>
      {collectionCount > 1 && (
        <label className="emboss-field">
          <span>Collection</span>
          <select
            aria-label="Collection"
            disabled={disabled}
            value={prop.collectionNumber ?? 0}
            onChange={(event) => {
              const index = Number(event.target.value);
              onChange({ collectionNumber: index > 0 ? index : null });
            }}
          >
            {Array.from({ length: collectionCount }, (_, index) => (
              <option key={index} value={index}>
                {index}
              </option>
            ))}
          </select>
        </label>
      )}
    </div>
  );
}
