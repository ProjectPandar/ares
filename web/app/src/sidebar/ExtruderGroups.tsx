import type { NozzleCountDialog as CountDialog } from "@ares-slicer/wasm";
import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { extruderState, isDual, setVolumeType, volumeTypeOptions } from "../state/extruders";
import { nozzleCountDialog } from "../state/nozzleCount";
import { selectDiameter } from "../state/printer";
import { nozzleOptions, type PrinterPanel } from "../state/printerPanel";
import { useApp } from "../state/store";
import { NozzleCountDialog } from "./NozzleCountDialog";

// Plater.cpp:2044-2045: config extruder 0 is the left nozzle, 1 the right one.
const TITLES = ["Left Nozzle", "Right Nozzle"];

/** Sidebar::priv::switch_diameter's "Switch diameter" question (Plater.cpp:1249-1272). */
function SwitchDiameter({
  panel,
  diameters,
  onClose,
}: {
  panel: PrinterPanel;
  diameters: [string, string];
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current!.showModal(), []);
  const choose = (diameter: string) => {
    dialog.current!.close();
    void selectDiameter(panel, diameter);
  };
  return (
    <dialog
      ref={dialog}
      className="dialog"
      role="alertdialog"
      aria-labelledby="switch-diameter-title"
      onClose={onClose}
    >
      <DialogHeader id="switch-diameter-title" title="Switch diameter" />
      <div className="dialog-body">
        <p className="notice warning" role="status">
          The software does not support using different diameter of nozzles for one print. If the left and right nozzles
          are inconsistent, we can only proceed with single-head printing. Please confirm which nozzle you would like to
          use for this project.
        </p>
      </div>
      <footer className="dialog-footer">
        <button className="button" onClick={() => dialog.current!.close()}>
          Cancel
        </button>
        <button className="button" onClick={() => choose(diameters[0])}>{`Left nozzle: ${diameters[0]}mm`}</button>
        <button className="button" onClick={() => choose(diameters[1])}>{`Right nozzle: ${diameters[1]}mm`}</button>
      </footer>
    </dialog>
  );
}

/**
 * ExtruderGroup (Plater.cpp:418-460, 1023-1140): each nozzle's diameter and, when it has a choice, its flow,
 * with the nozzle count badge and its edit button (Plater.cpp:680-695).
 */
export function ExtruderGroups() {
  const panel = useApp((state) => state.printerPanel);
  const volumeTypeDef = useApp((state) => state.configDefs.get("nozzle_volume_type"));
  const nozzleCount = useApp((state) => state.nozzleCount);
  const plater = useApp((state) => state.plater);
  // Re-render on the values extruderState reads.
  useApp((state) => state.presetSelection);
  useApp((state) => state.overrides);
  useApp((state) => state.scene);
  // Each question is its own dialog: the close event of a dismissed one arrives after the click.
  const [mismatch, setMismatch] = useState<{
    id: number;
    diameters: [string, string];
  } | null>(null);
  const [countDialog, setCountDialog] = useState<{ id: number; dialog: CountDialog } | null>(null);
  if (!isDual(panel) || !volumeTypeDef) return null;
  const { volumeTypes } = extruderState();
  const nozzles = [nozzleOptions(panel, 0), nozzleOptions(panel, 1)];
  const pickDiameter = (extruder: number, diameter: string) => {
    const pair: [string, string] = extruder === 0 ? [diameter, nozzles[1].selected] : [nozzles[0].selected, diameter];
    if (pair[0] === pair[1]) void selectDiameter(panel, diameter);
    else setMismatch((current) => ({ id: (current?.id ?? 0) + 1, diameters: pair }));
  };
  const editCount = async (extruder: number) => {
    const dialog = await nozzleCountDialog(extruder);
    if (dialog) setCountDialog((current) => ({ id: (current?.id ?? 0) + 1, dialog }));
  };
  return (
    <div className="extruder-groups">
      {TITLES.map((title, extruder) => {
        const flows = volumeTypeOptions(panel, extruder, volumeTypeDef.enum_values, !!nozzleCount?.hybrid[extruder]);
        const badge = nozzleCount?.badges[extruder] ?? null;
        return (
          <fieldset key={title} className="extruder-group" aria-label={title}>
            <legend>{badge === null ? title : `${title} (${badge})`}</legend>
            {badge !== null && plater && (
              <button
                className="button"
                type="button"
                aria-label="Edit nozzle count"
                onClick={() => void editCount(extruder)}
              >
                {"✎"}
              </button>
            )}
            <label className="kv-row">
              <span>Diameter</span>
              <select
                className="option-select printer-select"
                aria-label={`${title} diameter`}
                value={nozzles[extruder].selected}
                onChange={(event) => pickDiameter(extruder, event.target.value)}
              >
                {nozzles[extruder].options.map((diameter) => (
                  <option key={diameter} value={diameter}>{`${diameter} mm`}</option>
                ))}
              </select>
            </label>
            {flows.length > 1 && (
              <label className="kv-row">
                <span>Flow</span>
                <select
                  className="option-select printer-select"
                  aria-label={`${title} flow`}
                  value={volumeTypes[extruder]}
                  onChange={(event) => setVolumeType(extruder, event.target.value)}
                >
                  {flows.map((flow) => (
                    <option key={flow} value={flow}>
                      {flow}
                    </option>
                  ))}
                </select>
              </label>
            )}
          </fieldset>
        );
      })}
      {mismatch && (
        <SwitchDiameter
          key={mismatch.id}
          panel={panel}
          diameters={mismatch.diameters}
          onClose={() => setMismatch((current) => (current?.id === mismatch.id ? null : current))}
        />
      )}
      {countDialog && (
        <NozzleCountDialog
          key={countDialog.id}
          opened={countDialog.dialog}
          onClose={() => setCountDialog((current) => (current?.id === countDialog.id ? null : current))}
        />
      )}
    </div>
  );
}
