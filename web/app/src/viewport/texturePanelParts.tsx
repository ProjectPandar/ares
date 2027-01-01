import { useEffect, useRef, useState } from "react";
import { fetchLibraryTexture, setTexturePicture } from "../state/textureDisplacement";
import { imageFileToTexture } from "./texturePictures";
import { showToolError } from "../state/toolError";
import { OrcaIcon } from "../shell/icons";
import { TEXTURE_PICTURES, texturePictureUrl } from "./texturePictures";

const PICTURE_ACCEPT = ".png,.jpg,.jpeg,.bmp,image/png,image/jpeg,image/bmp";

export function DragNumberField({
  label,
  value,
  min,
  max,
  step,
  digits,
  unit,
  title,
  disabled,
  hideLabel,
  onChange,
  onBegin,
  onRelease,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  digits: number;
  unit: string;
  title?: string;
  disabled?: boolean;
  hideLabel?: boolean;
  onChange: (value: number) => void;
  onBegin?: () => void;
  onRelease?: () => void;
}) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const drag = useRef<{ x: number; value: number } | null>(null);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (editing) input.current?.select();
  }, [editing]);
  const display =
    unit === "°" ? `${value.toFixed(digits)}°` : unit ? `${value.toFixed(digits)} ${unit}` : value.toFixed(digits);
  const clamp = (next: number) => Math.min(max, Math.max(min, next));
  const rounded = (next: number) => Number((Math.round(next / step) * step).toFixed(digits));
  const startEdit = () => {
    if (disabled) return;
    onBegin?.();
    setDraft(value.toFixed(digits));
    setEditing(true);
  };
  const commit = () => {
    if (!editing) return;
    const parsed = Number(draft.replace(",", "."));
    setEditing(false);
    if (Number.isFinite(parsed)) onChange(rounded(clamp(parsed)));
    onRelease?.();
  };
  return (
    <div className={`texture-number${hideLabel ? " compact" : ""}`} title={title}>
      {!hideLabel && <span className="texture-float-label">{label}</span>}
      <input
        ref={input}
        className="texture-number-input"
        type="text"
        inputMode="decimal"
        aria-label={label}
        value={editing ? draft : display}
        readOnly={!editing}
        disabled={disabled}
        onPointerDown={(event) => {
          if (disabled || editing) return;
          onBegin?.();
          event.currentTarget.setPointerCapture(event.pointerId);
          drag.current = { x: event.clientX, value };
        }}
        onPointerMove={(event) => {
          if (!drag.current) return;
          const next = drag.current.value + ((event.clientX - drag.current.x) * (max - min)) / 300;
          onChange(rounded(clamp(next)));
        }}
        onPointerUp={(event) => {
          if (!drag.current) return;
          drag.current = null;
          event.currentTarget.releasePointerCapture(event.pointerId);
          onRelease?.();
        }}
        onPointerCancel={() => {
          drag.current = null;
        }}
        onDoubleClick={startEdit}
        onChange={(event) => setDraft(event.target.value)}
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === "Enter") commit();
          if (event.key === "Escape") {
            setEditing(false);
            onRelease?.();
          }
        }}
      />
      <button
        type="button"
        className="texture-edit-button"
        aria-label={`Edit ${label}`}
        title={`Edit ${label}`}
        disabled={disabled}
        onClick={() => (editing ? commit() : startEdit())}
      >
        <OrcaIcon name="edit" size={16} />
      </button>
    </div>
  );
}

export function LayerPicker({
  object,
  slot,
  currentName,
  onClose,
}: {
  object: number;
  slot: number;
  currentName: string;
  onClose: () => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const choose = (name: string, custom = false) => {
    setBusy(true);
    void fetchLibraryTexture(name)
      .then((asset) => setTexturePicture(object, slot, asset, custom))
      .then(onClose)
      .catch(showToolError)
      .finally(() => setBusy(false));
  };
  const chooseFile = (file: File) => {
    setBusy(true);
    void imageFileToTexture(file)
      .then((asset) => setTexturePicture(object, slot, asset, true))
      .then(onClose)
      .catch(showToolError)
      .finally(() => setBusy(false));
  };
  return (
    <div className="texture-picker" role="dialog" aria-label="Choose a texture">
      <header className="texture-picker-header">
        <strong>Choose a texture</strong>
        <button type="button" className="texture-picker-close" aria-label="Close" onClick={onClose}>
          ×
        </button>
      </header>
      <div className="texture-picker-scroll">
        <div className="texture-picker-section">Built-in</div>
        <div className="texture-picker-grid" role="group" aria-label="Built-in">
          {TEXTURE_PICTURES.map((name) => (
            <button
              key={name}
              type="button"
              className="texture-picker-tile"
              aria-label={name}
              aria-pressed={currentName === name}
              title={name}
              disabled={busy}
              onClick={() => choose(name)}
            >
              <img src={texturePictureUrl(name)} alt="" loading="lazy" draggable={false} />
            </button>
          ))}
        </div>
        <div className="texture-picker-section">My textures</div>
        <div className="texture-picker-grid texture-picker-own">
          <button
            type="button"
            className="texture-picker-tile texture-picker-add"
            aria-label="Import custom texture"
            title="Import your own image as a height map. It is converted to the format the slicer bakes from and saved to your personal texture folder, kept separate from the textures shipped with OrcaSlicer."
            disabled={busy}
            onClick={() => input.current?.click()}
          >
            +
          </button>
          <input
            ref={input}
            type="file"
            accept={PICTURE_ACCEPT}
            aria-label="Choose a texture image (height map)"
            hidden
            onChange={(event) => {
              const file = event.target.files?.[0];
              event.target.value = "";
              if (file) chooseFile(file);
            }}
          />
        </div>
        <p className="texture-picker-hint">
          PNG, JPG or BMP - converted to a height map on import. Hover one of yours to remove it.
        </p>
      </div>
    </div>
  );
}
