import { useEffect, useId, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { applyPlateSequences, layer, type SequenceInput, valid } from "../state/plateSequences";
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
  const [invalid, setInvalid] = useState(false);
  const [applying, setApplying] = useState(false);
  useEffect(() => dialog.current!.showModal(), []);
  const close = () => dialog.current!.close();
  const confirm = () => {
    // EVT_SET_BED_TYPE_CONFIRM checks every range, shown or not, before the plate takes the rows.
    if (ranges.some((range) => !valid(range.begin) || !valid(range.end))) {
      setInvalid(true);
      return;
    }
    setApplying(true);
    const sequences = {
      firstLayer: firstCustom ? first : [],
      otherLayers: othersCustom
        ? ranges.map((range) => ({ begin: layer(range.begin), end: layer(range.end), order: range.order }))
        : [],
    };
    // The plate holds the sequences before the dialog is gone, so the next request reads them.
    void applyPlateSequences(input.plate, sequences).finally(close);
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
      {invalid && <InvalidLayer onClose={() => setInvalid(false)} />}
    </>
  );
}
