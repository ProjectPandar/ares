import type { FlushingVolumes } from "@ares-slicer/wasm";
import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { extruderLabels, storeFlushingVolumes } from "../state/flushingVolumes";
import { useApp } from "../state/store";

/** `g_min_flush_multiplier` and `g_max_flush_multiplier` (WipeTowerDialog.cpp:236-237). */
const MIN_MULTIPLIER = 0;
const MAX_MULTIPLIER = 3;
/** updateVolumeRange's `TYPICAL_MAX_FLUSH_VOLUME` (WipingDialog.html:455-460). */
const TYPICAL_MAX_FLUSH_VOLUME = 900;

/** rawToDislay (WipingDialog.html:471-473). */
const toDisplay = (raw: number, multiplier: number) => Math.round(raw * multiplier);
/** displayToRaw (475-480). */
const toRaw = (display: number, multiplier: number) => (multiplier === 0 ? 0 : Math.round(display / multiplier));

/** getLuminance (447-453): a header swatch's text is black on a light colour. */
function textColour(colour: string) {
  const hex = colour.replace(/^#/, "");
  const [r, g, b] = [0, 2, 4].map((at) => parseInt(hex.slice(at, at + 2), 16));
  return (0.299 * r + 0.587 * g + 0.114 * b) / 255 > 0.5 ? "black" : "white";
}

/**
 * "Flushing volumes for filament change" (WipingDialog, WipeTowerDialog.cpp:459-611, and
 * resources/web/flush/WipingDialog.html): a p x p table per nozzle over the physical slots, shown times the nozzle's
 * multiplier. OK stores every nozzle's matrix and multiplier; Cancel and Escape store nothing.
 */
export function FlushingVolumesDialog({ data, onClose }: { data: FlushingVolumes; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const modelId = useApp((state) => state.printerPanel?.info.model_id);
  const count = data.colours.length;
  const slots = data.colours.map((_, index) => index);
  const [nozzle, setNozzle] = useState(0);
  const [raws, setRaws] = useState(() => data.nozzles.map(({ matrix }) => matrix.slice()));
  const [multipliers, setMultipliers] = useState(() => data.nozzles.map(({ multiplier }) => multiplier));
  const [multiplierText, setMultiplierText] = useState(String(multipliers[0]));
  const { minVolume, maxVolume, defaults } = data.nozzles[nozzle];
  // limitDisplayVal (482-490).
  const limit = (value: number) => (Number.isNaN(value) || value < 0 ? 0 : Math.min(value, maxVolume));
  const displayed = (raw: number[], multiplier: number) =>
    raw.map((value, cell) => (cell % (count + 1) === 0 ? 0 : limit(toDisplay(value, multiplier))));
  const [display, setDisplay] = useState(() => displayed(raws[0], multipliers[0]));
  useEffect(() => dialog.current!.showModal(), []);

  const multiplier = multipliers[nozzle];
  // updateTable (388-403): shows a nozzle's raw volumes.
  const showTable = (index: number, raw: number[]) => {
    setRaws((current) => current.map((matrix, at) => (at === index ? raw.slice() : matrix)));
    setDisplay(displayed(raw, multipliers[index]));
  };
  // onCellInput (578-590).
  const editCell = (cell: number, text: string) => {
    const value = limit(parseInt(text, 10));
    setDisplay((current) => current.map((shown, at) => (at === cell ? value : shown)));
    setRaws((current) =>
      current.map((matrix, at) =>
        at === nozzle ? matrix.map((raw, index) => (index === cell ? toRaw(value, multiplier) : raw)) : matrix,
      ),
    );
  };
  // onMultiplierChange (600-625): the field is rewritten only when it is clamped.
  const editMultiplier = (text: string) => {
    let value = parseFloat(text);
    if (Number.isNaN(value)) value = 1;
    if (value < MIN_MULTIPLIER || value > MAX_MULTIPLIER) {
      value = Math.min(Math.max(value, MIN_MULTIPLIER), MAX_MULTIPLIER);
      text = String(value);
    }
    setMultiplierText(text);
    setMultipliers((current) => current.map((shown, at) => (at === nozzle ? value : shown)));
    setDisplay(displayed(raws[nozzle], value));
  };
  // handleExtruderSelect (592-598).
  const selectNozzle = (index: number) => {
    setNozzle(index);
    setMultiplierText(String(multipliers[index]));
    setDisplay(displayed(raws[index], multipliers[index]));
  };

  // updateWarningTexts (627-667).
  const cellColour = (cell: number) => {
    const value = display[cell];
    if (value < minVolume || value > maxVolume) return "red";
    return value !== toDisplay(defaults[cell], multiplier) ? "orange" : undefined;
  };
  const offDiagonal = display.map((_, cell) => cell).filter((cell) => cell % (count + 1) !== 0);
  const exception = offDiagonal.some((cell) => cellColour(cell) === "red");
  const [left, right] = extruderLabels(modelId);
  const swatch = (index: number) => (
    <div
      className="flushing-swatch"
      style={{ background: data.colours[index], color: textColour(data.colours[index]) }}
    >
      {index + 1}
    </div>
  );
  return (
    <dialog ref={dialog} className="dialog flushing-volumes" aria-labelledby="flushing-title" onClose={onClose}>
      <DialogHeader
        id="flushing-title"
        title="Flushing volumes for filament change"
        close={() => dialog.current!.close()}
      />
      <div className="dialog-body">
        {/* BuildTextObjStr (WipeTowerDialog.cpp:420-421). */}
        <div className="flushing-tip">
          Orca would re-calculate your flushing volumes everytime the filaments color changed or filaments changed. You
          could disable the auto-calculate in Orca Slicer &gt; Preferences
        </div>
        <div className="flushing-tools">
          <button type="button" className="button" onClick={() => showTable(nozzle, defaults)}>
            Re-calculate
          </button>
          {data.nozzles.length > 1 && (
            <select aria-label="Extruder" value={nozzle} onChange={(event) => selectNozzle(Number(event.target.value))}>
              <option value={0}>{left}</option>
              <option value={1}>{right}</option>
            </select>
          )}
        </div>
        <div className="flushing-table-scroll">
          <table className="flushing-table">
            <thead>
              <tr>
                <th>from/to</th>
                {slots.map((to) => (
                  <th key={to}>{swatch(to)}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {slots.map((from) => (
                <tr key={from}>
                  <th>{swatch(from)}</th>
                  {slots.map((to) => {
                    const cell = from * count + to;
                    return (
                      <td key={to}>
                        <input
                          type="number"
                          aria-label={`Flushing volume from filament ${from + 1} to filament ${to + 1}`}
                          value={display[cell]}
                          readOnly={from === to}
                          style={from === to ? undefined : { color: cellColour(cell) }}
                          onChange={(event) => from !== to && editCell(cell, event.target.value)}
                        />
                      </td>
                    );
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <div className="flushing-text">Flushing volume (mm³) for each filament pair.</div>
        <div className={`flushing-text${exception ? " warning-text" : ""}`}>
          Suggestion: Flushing Volume in range [{minVolume}, {TYPICAL_MAX_FLUSH_VOLUME}]
        </div>
        <label className="flushing-multiplier">
          <span>Multiplier</span>
          <input
            type="number"
            step={0.1}
            value={multiplierText}
            style={parseFloat(multiplierText) !== 1 ? { color: "orange" } : undefined}
            onChange={(event) => editMultiplier(event.target.value)}
          />
        </label>
        <div className="flushing-text">
          The multiplier should be in range [{MIN_MULTIPLIER}, {MAX_MULTIPLIER}].
        </div>
      </div>
      <footer className="dialog-footer">
        <button className="button" onClick={() => dialog.current!.close()}>
          Cancel
        </button>
        <button
          className="button primary"
          onClick={() => {
            void storeFlushingVolumes(raws, multipliers);
            dialog.current!.close();
          }}
        >
          OK
        </button>
      </footer>
    </dialog>
  );
}
