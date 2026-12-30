import { useRef } from "react";
import type { TextFontMetadata } from "@ares-slicer/wasm";
import type { EmbossFontEntry } from "../state/embossFonts";

/** The Font row: face list, Add font…, bold/italic or Apply when a project font is missing. */
export function EmbossFontRow({
  fonts,
  path,
  unknown,
  pendingPath,
  metadata,
  disabled,
  onSelect,
  onAdd,
  onApply,
  onBold,
  onItalic,
}: {
  fonts: readonly EmbossFontEntry[];
  path: string;
  unknown: boolean;
  pendingPath: string;
  metadata: TextFontMetadata | null;
  disabled: boolean;
  onSelect: (path: string) => void;
  onAdd: (file: File) => void;
  onApply: () => void;
  onBold: () => void;
  onItalic: () => void;
}) {
  const fileInput = useRef<HTMLInputElement>(null);
  const bold = metadata?.bold || false;
  const italic = metadata?.italic || false;
  return (
    <div className="emboss-font-row">
      <label className="emboss-field emboss-font-field">
        <span>Font</span>
        <select
          aria-label="Font"
          disabled={disabled}
          value={unknown ? pendingPath : path}
          onChange={(event) => onSelect(event.target.value)}
        >
          {unknown && !fonts.some((font) => font.path === pendingPath) && (
            <option value={pendingPath}>{pendingPath}</option>
          )}
          {fonts.map((font) => (
            <option key={font.path} value={font.path}>
              {font.label}
            </option>
          ))}
        </select>
      </label>
      <button type="button" className="button" disabled={disabled} onClick={() => fileInput.current?.click()}>
        Add font…
      </button>
      <input
        ref={fileInput}
        type="file"
        accept=".ttf,.ttc,.otf"
        hidden
        onChange={(event) => {
          const file = event.target.files?.[0];
          if (file) onAdd(file);
          event.target.value = "";
        }}
      />
      {unknown ? (
        <button type="button" className="button" disabled={!pendingPath || disabled} onClick={onApply}>
          Apply
        </button>
      ) : (
        <>
          <button
            type="button"
            className="button emboss-style-button"
            aria-label="Bold"
            aria-pressed={bold}
            title={bold ? "Unset bold" : "Set bold"}
            disabled={disabled}
            onClick={onBold}
          >
            <b>B</b>
          </button>
          <button
            type="button"
            className="button emboss-style-button"
            aria-label="Italic"
            aria-pressed={italic}
            title={italic ? "Unset italic" : "Set italic"}
            disabled={disabled}
            onClick={onItalic}
          >
            <i>I</i>
          </button>
        </>
      )}
    </div>
  );
}
