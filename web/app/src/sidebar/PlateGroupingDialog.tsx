import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { slicePlate } from "../state/actions";
import { applyPlateGrouping, type GroupingInput, type GroupingPage, openingPage } from "../state/plateGrouping";
import { useApp } from "../state/store";
import { stringList } from "./options";

const PAGES: readonly GroupingPage[] = ["Auto", "Custom"];
const NOZZLES = [
  [1, "Left Nozzle", "right"],
  [2, "Right Nozzle", "left"],
] as const;
// FilamentMapPanel.cpp:690-696.
const AUTO_MODES = [
  [
    "Filament-Saving Mode",
    "Generates filament grouping for the left and right nozzles based on the most filament-saving principles to minimize waste.",
  ],
  [
    "Convenience Mode",
    "Generates filament grouping for the left and right nozzles based on the printer's actual filament status, reducing the need for manual filament adjustment.",
  ],
] as const;

/**
 * FilamentMapDialog of one plate (FilamentMapDialog.cpp:226-300): the Auto and Custom capsules
 * (`show_default` is false from the plate's icon). Auto offers Filament-Saving Mode, Convenience
 * Mode waiting on a synced printer; Custom lists the plate's filaments under the left and right
 * nozzles (FilamentMapManualPanel, FilamentMapPanel.cpp:299-412).
 */
export function PlateGroupingDialog({ input, onClose }: { input: GroupingInput; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [page, setPage] = useState(openingPage(input.mode));
  const [maps, setMaps] = useState(input.maps);
  const [applying, setApplying] = useState(false);
  const settings = useApp((state) => state.scene?.settings ?? null);
  useEffect(() => dialog.current!.showModal(), []);
  const colours = stringList(settings?.filament, "filament_colour");
  const types = stringList(settings?.filament, "filament_type");
  const close = () => dialog.current!.close();
  const shown = (index: number) => input.used.includes(index + 1);
  const other = (nozzle: number) => (nozzle === 1 ? 2 : 1);
  return (
    <dialog ref={dialog} className="dialog plate-grouping" aria-labelledby="plate-grouping-title" onClose={onClose}>
      <DialogHeader id="plate-grouping-title" title="Filament grouping" close={close} />
      <div className="dialog-body">
        <div className="plate-grouping-pages">
          {PAGES.map((value) => (
            <button
              key={value}
              type="button"
              className="plate-grouping-capsule"
              aria-pressed={page === value}
              onClick={() => setPage(value)}
            >
              {value}
            </button>
          ))}
        </div>
        {page === "Auto" ? (
          <div role="radiogroup" aria-label="Auto grouping" className="filament-map-modes">
            {AUTO_MODES.map(([label, detail], index) => (
              <label key={label} className="filament-map-mode" title={detail}>
                <input type="radio" name="plate-grouping-auto" checked={index === 0} disabled={index === 1} readOnly />
                {label}
                {index === 1 && <span className="filament-map-note">(Sync with printer)</span>}
              </label>
            ))}
          </div>
        ) : (
          <>
            <p>We will slice according to this grouping method:</p>
            <div className="plate-grouping-nozzles">
              {NOZZLES.map(([nozzle, title, side]) => (
                <div key={nozzle} role="group" aria-label={title} className="filament-map-nozzle">
                  <div className="combo-group-title">{title}</div>
                  <ul>
                    {maps.map(
                      (value, index) =>
                        value === nozzle &&
                        shown(index) && (
                          <li key={index}>
                            <button
                              type="button"
                              className="filament-map-chip"
                              aria-label={`Move filament ${index + 1} to the ${side} nozzle`}
                              title={`Move filament ${index + 1} to the ${side} nozzle`}
                              onClick={() => setMaps(maps.map((at, i) => (i === index ? other(at) : at)))}
                            >
                              <span className="filament-swatch" style={{ background: colours[index] ?? "#888" }}>
                                {index + 1}
                              </span>
                              <span>{types[index]}</span>
                            </button>
                          </li>
                        ),
                    )}
                  </ul>
                </div>
              ))}
              {/* FilamentMapManualPanel::OnSwitchFilament: the listed filaments change nozzles. */}
              <button
                type="button"
                className="button plate-grouping-switch"
                aria-label="Switch nozzles"
                title="Switch nozzles"
                onClick={() => setMaps(maps.map((at, index) => (shown(index) ? other(at) : at)))}
              >
                {"⇄"}
              </button>
            </div>
            <p className="plate-grouping-tip">Tip: You can drag the filaments to reassign them to different nozzles.</p>
          </>
        )}
      </div>
      <footer className="dialog-footer">
        <button className="button" type="button" onClick={close}>
          Cancel
        </button>
        <button
          className="button primary"
          type="button"
          disabled={applying}
          onClick={() => {
            setApplying(true);
            // The plate holds the grouping before the dialog is gone, so the next request reads it.
            void applyPlateGrouping(input, page, maps)
              .then((changed) => {
                close();
                if (input.reslice && changed) void slicePlate();
              })
              .finally(close);
          }}
        >
          OK
        </button>
      </footer>
    </dialog>
  );
}
