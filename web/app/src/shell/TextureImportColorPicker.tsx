import { useState } from "react";
import { DialogHeader } from "./DialogHeader";

export function TextureImportColorPicker({
  onCancel,
  onConfirm,
}: {
  onCancel: () => void;
  onConfirm: (hex: string) => void;
}) {
  const [hex, setHex] = useState("#000000");
  const valid = /^#[0-9a-fA-F]{6}$/.test(hex);
  const normalized = hex.toUpperCase();
  return (
    <div className="ti-decompose-overlay" role="dialog" aria-modal="true" aria-labelledby="ti-color-picker-title">
      <div className="ti-decompose-dialog ti-color-picker">
        <DialogHeader id="ti-color-picker-title" title="Color Picker" close={onCancel} />
        <div className="dialog-body ti-color-picker-body">
          <label className="ti-color-picker-field">
            <span>Hex color</span>
            <input aria-label="Hex color" type="text" value={hex} onChange={(event) => setHex(event.target.value)} />
          </label>
          <input
            aria-label="Color"
            type="color"
            value={valid ? hex.toLowerCase() : "#000000"}
            onChange={(event) => setHex(event.target.value.toUpperCase())}
          />
        </div>
        <div className="dialog-footer">
          <button type="button" className="button" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="button primary" disabled={!valid} onClick={() => onConfirm(normalized)}>
            OK
          </button>
        </div>
      </div>
    </div>
  );
}
