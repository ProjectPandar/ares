import { useRef, useState } from "react";
import { fetchLibraryTexture, imageFileToTexture, setTexturePicture } from "../state/textureDisplacement";
import { showToolError } from "../state/toolError";
import { TEXTURE_PICTURES, texturePictureUrl } from "./texturePictures";

const PICTURE_ACCEPT = ".png,.jpg,.jpeg,.bmp,image/png,image/jpeg,image/bmp";

export function FloatRow({
  label,
  value,
  min,
  max,
  step,
  display,
  title,
  disabled,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  display: string;
  title?: string;
  disabled?: boolean;
  onChange: (value: number) => void;
}) {
  return (
    <label className="texture-float-row" title={title} data-disabled={disabled ? "" : undefined}>
      <span className="texture-float-label">{label}</span>
      <input
        type="range"
        aria-label={`${label} slider`}
        min={min}
        max={max}
        step={step}
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(Number(event.target.value))}
      />
      <input
        type="number"
        aria-label={label}
        min={min}
        max={max}
        step={step}
        value={value}
        disabled={disabled}
        onChange={(event) => {
          const next = Number(event.target.value);
          if (Number.isFinite(next)) onChange(Math.min(max, Math.max(min, next)));
        }}
      />
      <span className="texture-float-unit">{display}</span>
    </label>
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
            title="Import your own image as a height map"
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
          PNG, JPG or BMP - converted to a height map on import. Your own file stays in the project.
        </p>
      </div>
    </div>
  );
}
