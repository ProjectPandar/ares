import { type ReactNode, useState } from "react";
import { DialogHeader } from "./DialogHeader";

export const REPAIR_TEXT =
  "The mesh has non-manifold geometry or open boundaries. You can import it as-is or repair it before importing.";
export const FAILURE_TEXT = "Computation failed. Please adjust parameters and retry.";
export const WARNING_TEXT =
  "Texture import failed. The model appears to contain texture data, but the texture import process could not be completed. The model will be imported as geometry only.";

export function SpinField({
  value,
  min,
  max,
  label,
  disabled,
  onChange,
}: {
  value: number;
  min: number;
  max: number;
  label: string;
  disabled: boolean;
  onChange: (value: number) => void;
}) {
  const [text, setText] = useState(String(value));
  const [lastValue, setLastValue] = useState(value);
  if (lastValue !== value) {
    setLastValue(value);
    setText(String(value));
  }
  return (
    <input
      className="ti-spin"
      type="text"
      inputMode="numeric"
      role="spinbutton"
      aria-label={label}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={value}
      disabled={disabled}
      value={text}
      onChange={(event) => {
        const raw = event.target.value;
        if (!/^\d+$/.test(raw)) {
          setText(String(value));
          return;
        }
        const next = Math.max(min, Math.min(max, Number.parseInt(raw, 10)));
        setText(String(next));
        if (next !== value) onChange(next);
      }}
      onBlur={() => setText(String(value))}
      onKeyDown={(event) => {
        if (event.key === "Enter") setText(String(value));
      }}
    />
  );
}

export function ModalOverlay({ title, message, children }: { title: string; message: string; children?: ReactNode }) {
  return (
    <div className="ti-overlay" role="dialog" aria-modal="true" aria-label={title}>
      <div className="ti-overlay-card">
        <DialogHeader id="ti-overlay-title" title={title} description={message} />
        {children && <div className="dialog-footer">{children}</div>}
      </div>
    </div>
  );
}

export function ProgressOverlay({ onCancel }: { onCancel: () => void }) {
  return (
    <div className="ti-progress" role="dialog" aria-modal="true" aria-label="Processing">
      <div className="ti-overlay-card">
        <DialogHeader id="ti-progress-title" title="Processing" description="Computing texture colors..." />
        <div className="dialog-footer">
          <button type="button" className="button" onClick={onCancel}>
            Cancel
          </button>
        </div>
      </div>
    </div>
  );
}
