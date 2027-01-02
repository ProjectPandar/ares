import { type PointerEvent, useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { recolourSlot, type SlotColours } from "../state/filamentColours";
import {
  activeColor,
  addGradientColor,
  createState,
  exportSelection,
  hslToRgb,
  MAX_GRADIENT_COLORS,
  type PickerState,
  pickerChanged,
  pickerInitial,
  pickerResult,
  pickerSelection,
  removeGradientColor,
  rgbToHsl,
  selectionBackground,
  setAlphaPercent,
  setHex,
  setMode,
  setRgb,
  toHex,
} from "./colourPickerModel";
import "./colourPicker.css";

const copy = (state: PickerState): PickerState => structuredClone(state);

/**
 * `show_default_color_picker` (PresetComboBoxes.cpp:1618-1627): `ColorPickerDialog` for a filament slot, with
 * gradients of up to 7 colours and alpha (ColorPickerDialog.hpp:23-44). Its page is
 * resources/web/dialog/ColorPickerDialog; the palettes, favourites and eyedropper are not ported. OK writes the
 * selection only when its encoded bytes changed (ColorPickerDialog.cpp:306-313).
 */
export function ColourPickerDialog({
  slot,
  value,
  onClose,
  allowGradient = true,
  allowAlpha = true,
  onResult,
}: {
  slot?: number;
  value: SlotColours;
  onClose: () => void;
  allowGradient?: boolean;
  allowAlpha?: boolean;
  onResult?: (selection: { colours: string[]; gradient: boolean }) => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const area = useRef<HTMLDivElement>(null);
  const filament = { primary: value.primary, colours: value.colours, gradient: value.gradient };
  const [initial] = useState(() => pickerInitial(filament));
  // A multi-colour value that is not a gradient is kept until another colour is chosen.
  const [preserved] = useState(() => pickerSelection(filament) === null);
  const [state, setState] = useState(() => createState(initial));
  const color = activeColor(state);
  const [hexText, setHexText] = useState<string | null>(null);
  const hsl = rgbToHsl(color[0], color[1], color[2]);
  useEffect(() => dialog.current!.showModal(), []);

  const update = (change: (next: PickerState) => unknown) => {
    const next = copy(state);
    if (change(next) === false) return;
    setState(next);
    setHexText(null);
  };
  const setHsl = (h: number, s: number, l: number) => update((next) => setRgb(next, hslToRgb(h, s, l)));
  const onArea = (event: PointerEvent<HTMLDivElement>) => {
    if (event.type === "pointermove" && !event.currentTarget.hasPointerCapture(event.pointerId)) return;
    if (event.type === "pointerdown") event.currentTarget.setPointerCapture(event.pointerId);
    const rect = area.current!.getBoundingClientRect();
    const x = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
    const y = Math.min(1, Math.max(0, (event.clientY - rect.top) / rect.height));
    setHsl(x * 360, hsl[1], 100 - y * 100);
  };
  const confirm = () => {
    const exported = allowAlpha
      ? state
      : { ...state, solid: [...state.solid.slice(0, 3), 255] as [number, number, number, number] };
    const result = exportSelection(exported);
    const { colours, gradient } = pickerResult(result);
    if (onResult) {
      onResult({ colours, gradient });
    } else if (slot !== undefined && pickerChanged(initial, result)) {
      void recolourSlot(slot, colours, gradient);
    }
    dialog.current?.close();
  };
  const number = (label: string, current: number, max: number, set: (value: number) => void) => (
    <label className="colour-number">
      <span>{label[0]}</span>
      <input
        type="number"
        aria-label={label}
        min={0}
        max={max}
        step={1}
        value={Math.round(current)}
        onChange={(event) => {
          if (event.target.value !== "") set(Number(event.target.value));
        }}
      />
    </label>
  );
  const rgb = (index: number) => (v: number) =>
    update((next) =>
      setRgb(
        next,
        color.slice(0, 3).map((c, i) => (i === index ? v : c)),
      ),
    );

  return (
    <dialog ref={dialog} className="dialog colour-picker" aria-labelledby="colour-picker-title" onClose={onClose}>
      <DialogHeader id="colour-picker-title" title="Color Picker" close={() => dialog.current!.close()} />
      <div className="dialog-body">
        {preserved && allowGradient && (
          <p>The current multi-color selection is kept until you choose a different color.</p>
        )}
        <div
          ref={area}
          className="colour-area"
          aria-hidden="true"
          style={{ filter: `saturate(${hsl[1]}%)` }}
          onPointerDown={onArea}
          onPointerMove={onArea}
        >
          <span className="colour-marker" style={{ left: `${(hsl[0] / 360) * 100}%`, top: `${100 - hsl[2]}%` }} />
        </div>
        <label className="colour-range">
          <span>Saturation</span>
          <input
            type="range"
            min={0}
            max={100}
            step={0.1}
            value={hsl[1]}
            onChange={(event) => setHsl(hsl[0], Number(event.target.value), hsl[2])}
          />
        </label>
        {allowGradient && (
          <label className="colour-mode">
            <input
              type="checkbox"
              aria-label="Gradient"
              checked={state.mode === "gradient"}
              onChange={(event) => update((next) => setMode(next, event.target.checked ? "gradient" : "solid"))}
            />
            <span>Solid</span>
            <span>Gradient</span>
          </label>
        )}
        {allowGradient && state.mode === "gradient" && (
          <div className="colour-stops" role="group" aria-label="Gradient">
            {state.gradient!.map((stop, index) => (
              <label key={index} className="colour-stop" style={{ background: toHex(stop) }}>
                <input
                  type="radio"
                  name="gradient-stop"
                  aria-label={`Gradient color ${index + 1}`}
                  checked={state.active === index}
                  onChange={() => update((next) => (next.active = index))}
                />
              </label>
            ))}
            <button
              type="button"
              className="button"
              title="Remove color"
              aria-label="Remove color"
              disabled={state.gradient!.length <= 2}
              onClick={() => update(removeGradientColor)}
            >
              −
            </button>
            <button
              type="button"
              className="button"
              title="Add color"
              aria-label="Add color"
              disabled={state.gradient!.length >= MAX_GRADIENT_COLORS}
              onClick={() => update(addGradientColor)}
            >
              +
            </button>
          </div>
        )}
        <div className="colour-fields">
          <label className="colour-hex">
            <span>#</span>
            <input
              type="text"
              aria-label="Hex color"
              maxLength={allowAlpha ? 9 : 7}
              spellCheck={false}
              autoComplete="off"
              value={hexText ?? toHex(color).slice(1, allowAlpha ? 9 : 7)}
              onChange={(event) => {
                const text = event.target.value;
                const next = copy(state);
                if (setHex(next, text.startsWith("#") ? text : `#${text}`)) setState(next);
                setHexText(text);
              }}
              onBlur={() => setHexText(null)}
            />
          </label>
          {allowAlpha && (
            <label className="colour-number" title="Opacity percent">
              <span>%</span>
              <input
                type="number"
                aria-label="Opacity percent"
                min={0}
                max={100}
                value={Math.round((color[3] * 100) / 255)}
                onChange={(event) => update((next) => setAlphaPercent(next, Number(event.target.value)))}
              />
            </label>
          )}
          {number("Hue", hsl[0], 360, (h) => setHsl(h, hsl[1], hsl[2]))}
          {number("Saturation", hsl[1], 100, (s) => setHsl(hsl[0], s, hsl[2]))}
          {number("Lightness", hsl[2], 100, (l) => setHsl(hsl[0], hsl[1], l))}
          {number("Red", color[0], 255, rgb(0))}
          {number("Green", color[1], 255, rgb(1))}
          {number("Blue", color[2], 255, rgb(2))}
        </div>
        <div className="colour-previews">
          <span
            className="colour-preview"
            title="Original color"
            style={{ background: selectionBackground(initial) }}
          />
          <span
            className="colour-preview"
            data-testid="colour-preview"
            style={{ background: selectionBackground(exportSelection(state)) }}
          />
        </div>
      </div>
      <footer className="dialog-footer">
        <button className="button primary" onClick={confirm}>
          OK
        </button>
        <button className="button" onClick={() => dialog.current!.close()}>
          Cancel
        </button>
      </footer>
    </dialog>
  );
}
