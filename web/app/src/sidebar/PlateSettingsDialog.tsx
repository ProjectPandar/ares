import { useEffect, useId, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { renamePlate } from "../state/menuCommands";
import { applyPlateSequences, layer, type SequenceInput, valid } from "../state/plateSequences";
import { applyPlatePrintSettings } from "../state/platePrintSettings";
import { bedTypeOptions, showsBedTypes } from "../state/printerPanel";
import { useApp } from "../state/store";
import { applyPlateSpiralMode } from "../state/spiralVase";
import { FilamentOrder } from "./FilamentOrder";
import { LayerRanges } from "./LayerRanges";

/** A sequence row's Auto and Customize choice. */
function SequenceChoice({
  label,
  custom,
  disabled,
  onChange,
}: {
  label: string;
  custom: boolean;
  disabled: boolean;
  onChange: (custom: boolean) => void;
}) {
  const id = useId();
  return (
    <div className="plate-settings-row">
      <label htmlFor={id}>{label}</label>
      <select
        id={id}
        value={custom ? "Customize" : "Auto"}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value === "Customize")}
      >
        <option value="Auto">Auto</option>
        <option value="Customize">Customize</option>
      </select>
    </div>
  );
}

const QUESTION =
  "Change these settings automatically?\nYes - Change these settings and enable spiral/vase mode automatically\nNo  - Cancel enabling spiral mode";

/** The Yes/No question of enabling spiral mode on a plate (`ConfigManipulation.cpp:1449-1467`). */
function SpiralQuestion({
  notice,
  applying,
  onYes,
  onNo,
}: {
  notice: string;
  applying: boolean;
  onYes: () => void;
  onNo: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current!.showModal(), []);
  return (
    <dialog ref={dialog} className="dialog" role="dialog" aria-label="Spiral mode" onClose={onNo}>
      <div className="dialog-body">
        <p className="notice">{`${notice}\n\n${QUESTION}`}</p>
      </div>
      <footer className="dialog-footer">
        <button className="button primary" type="button" disabled={applying} onClick={onYes}>
          Yes
        </button>
        <button className="button" type="button" disabled={applying} onClick={() => dialog.current!.close()}>
          No
        </button>
      </footer>
    </dialog>
  );
}

/** The MessageDialog an invalid layer number shows on OK (PlateSettingsDialog.cpp:283-291). */
function InvalidLayer({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current!.showModal(), []);
  return (
    <dialog
      ref={dialog}
      className="dialog"
      role="alertdialog"
      aria-labelledby="plate-settings-invalid"
      onClose={(event) => {
        event.stopPropagation();
        onClose();
      }}
    >
      <div className="dialog-body">
        <p id="plate-settings-invalid" className="notice warning">
          Please input layer value (&gt;= 2).
        </p>
      </div>
      <footer className="dialog-footer">
        <button className="button primary" type="button" onClick={() => dialog.current!.close()}>
          OK
        </button>
      </footer>
    </dialog>
  );
}

/**
 * PlateSettingsDialog of one plate from its icon (PlateSettingsDialog.cpp:400-560): the first-layer and other-layers
 * filament sequence rows, each Auto or Customize. Customize shows the first layer's drag list, or the other layers'
 * ranges (OtherLayersSeqPanel). A mixed filament greys out both choices.
 */
export function PlateSettingsDialog({ input, onClose }: { input: SequenceInput; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [firstCustom, setFirstCustom] = useState(input.firstCustom);
  const [first, setFirst] = useState(input.first);
  const [othersCustom, setOthersCustom] = useState(input.othersCustom);
  const [ranges, setRanges] = useState(input.ranges);
  const [plateName, setPlateName] = useState(input.name);
  const panel = useApp((state) => state.printerPanel);
  const bedDef = useApp((state) => state.configDefs.get("curr_bed_type"));
  const bedOptions = panel && bedDef ? bedTypeOptions(bedDef, panel) : [];
  const bedEnabled = panel ? showsBedTypes(panel) : false;
  const [bedType, setBedType] = useState(input.bedType ?? "");
  const [printSequence, setPrintSequence] = useState<"" | "by layer" | "by object">(input.printSequence ?? "");
  const [spiralChoice, setSpiralChoice] = useState<SequenceInput["spiralChoice"]>(input.spiralChoice);
  const [asking, setAsking] = useState(false);
  const [invalid, setInvalid] = useState(false);
  const [applying, setApplying] = useState(false);
  useEffect(() => dialog.current!.showModal(), []);
  const close = () => dialog.current!.close();
  const sequences = {
    firstLayer: firstCustom ? first : [],
    otherLayers: othersCustom
      ? ranges.map((range) => ({ begin: layer(range.begin), end: layer(range.end), order: range.order }))
      : [],
  };
  const spiralValue = spiralChoice === "Enable" ? true : spiralChoice === "Disable" ? false : undefined;
  // Native applies the sequences before set_spiral_vase_mode; `null` is its No answer (no spiral change).
  const apply = (spiral: boolean | undefined | null) => {
    setApplying(true);
    const chosenBed = bedOptions.some(({ value }) => value === bedType) ? bedType : undefined;
    void applyPlatePrintSettings(input.plate, chosenBed, printSequence || undefined)
      .then(() => applyPlateSequences(input.plate, sequences))
      .then(() => (spiral === null ? undefined : applyPlateSpiralMode(input.plate, spiral)))
      .then(() => renamePlate(input.plate, plateName))
      .finally(close);
  };
  const confirm = () => {
    // EVT_SET_BED_TYPE_CONFIRM checks every range, shown or not, before the plate takes the rows.
    if (ranges.some((range) => !valid(range.begin) || !valid(range.end))) {
      setInvalid(true);
      return;
    }
    if (spiralChoice === "Enable" && !input.spiralEffective) {
      setAsking(true);
      return;
    }
    apply(spiralValue);
  };
  return (
    <>
      <dialog
        ref={dialog}
        className="dialog plate-settings"
        aria-labelledby="plate-settings-title"
        onClose={(event) => {
          if (event.target === event.currentTarget) onClose();
        }}
      >
        <DialogHeader id="plate-settings-title" title="Plate Settings" close={close} />
        <div className="dialog-body">
          <div className="plate-settings-row">
            <label htmlFor="plate-name">Plate name</label>
            <input
              id="plate-name"
              type="text"
              maxLength={250}
              value={plateName}
              onChange={(event) => setPlateName(event.target.value)}
            />
          </div>
          <div className="plate-settings-row">
            <label htmlFor="plate-bed-type">Bed type</label>
            <select
              id="plate-bed-type"
              value={bedOptions.some(({ value }) => value === bedType) ? bedType : ""}
              disabled={!bedEnabled}
              onChange={(event) => setBedType(event.target.value)}
            >
              <option value="">Same as Global Plate Type</option>
              {bedOptions.map(({ value, label }) => (
                <option key={value} value={value}>
                  {label}
                </option>
              ))}
            </select>
          </div>
          <div className="plate-settings-row">
            <label htmlFor="plate-print-sequence">Print sequence</label>
            <select
              id="plate-print-sequence"
              value={printSequence}
              onChange={(event) => setPrintSequence(event.target.value as "" | "by layer" | "by object")}
            >
              <option value="">Same as Global Print Sequence</option>
              <option value="by layer">By Layer</option>
              <option value="by object">By Object</option>
            </select>
          </div>
          <div className="plate-settings-row">
            <label htmlFor="plate-spiral-mode">Spiral vase</label>
            <select
              id="plate-spiral-mode"
              value={spiralChoice}
              onChange={(event) => setSpiralChoice(event.target.value as SequenceInput["spiralChoice"])}
            >
              <option value="Same as Global">Same as Global</option>
              <option value="Enable">Enable</option>
              <option value="Disable">Disable</option>
            </select>
          </div>
          <SequenceChoice
            label="First layer filament sequence"
            custom={firstCustom}
            disabled={input.mixed}
            onChange={setFirstCustom}
          />
          {firstCustom && (
            <FilamentOrder
              label="First layer filament order"
              order={first}
              colours={input.colours}
              onChange={setFirst}
            />
          )}
          <SequenceChoice
            label="Other layer filament sequence"
            custom={othersCustom}
            disabled={input.mixed}
            onChange={setOthersCustom}
          />
          {othersCustom && <LayerRanges ranges={ranges} colours={input.colours} onChange={setRanges} />}
          {input.mixed && (
            <p className="notice warning">
              The filament list contains mixed filaments. Custom filament sequence will not take effect.
            </p>
          )}
        </div>
        <footer className="dialog-footer">
          <button className="button primary" type="button" disabled={applying} onClick={confirm}>
            OK
          </button>
          <button className="button" type="button" onClick={close}>
            Cancel
          </button>
        </footer>
      </dialog>
      {asking && (
        <SpiralQuestion notice={input.notice} applying={applying} onYes={() => apply(true)} onNo={() => apply(null)} />
      )}
      {invalid && <InvalidLayer onClose={() => setInvalid(false)} />}
    </>
  );
}
