// Legend Filament Grouping recommendation (`GCodeViewer.cpp:3770-4037`, `:5623-5625`).
import type { Toolpaths } from "@ares-slicer/wasm";
import { useState } from "react";
import { slicePlate } from "../state/actions";
import { extruderState } from "../state/extruders";
import { openPlateGroupingDialog, readPlateGrouping, writePlateGrouping } from "../state/plateGrouping";
import { useApp } from "../state/store";
import { stringList } from "../sidebar/options";

const SUPPORT_PREFIX_TYPES = new Set(["PLA", "PA", "ABS"]);

/** `get_filament_display_type` (`GCodeViewer.cpp:3855-3860`). */
function displayType(type: string, support: boolean): string {
  return support && SUPPORT_PREFIX_TYPES.has(type) ? `Sup.${type}` : type;
}

/** `render_legend_color_arr_recommen` (`GCodeViewer.cpp:3770-4037`). */
export function LegendFilamentGrouping({ toolpaths, viewType }: { toolpaths: Toolpaths; viewType: string }) {
  const panel = useApp((state) => state.printerPanel);
  const scene = useApp((state) => state.scene);
  const plateGrouping = useApp((state) => state.plateGrouping);
  const currentPlate = useApp((state) => state.currentPlate);
  const [confirming, setConfirming] = useState(false);
  if (!panel?.bbl || panel.nozzleDiameters.length <= 1) return null;
  if (viewType !== "Summary" && viewType !== "ColorPrint") return null;
  const settings = scene?.settings ?? null;
  const filamentSettings = scene?.filamentSettings ?? settings?.filament ?? null;
  const colours = stringList(settings?.filament, "filament_colour");
  const types = stringList(filamentSettings ?? undefined, "filament_type");
  const support = stringList(filamentSettings ?? undefined, "filament_is_support").map(
    (value) => value === "1" || value.toLowerCase() === "true",
  );
  const used = toolpaths.filamentLegend.rows.map((row) => row.extruderId);
  const fallbackMaps = extruderState().storedMap.map(Number);
  const maps = plateGrouping?.maps ?? used.map((_, index) => fallbackMaps[index] ?? 1);
  const nozzle = (filament: number) => (maps[filament] === 1 ? 1 : 2);
  const filaments = (side: number) => used.filter((filament) => nozzle(filament) === side);
  const legend = toolpaths.filamentLegend;
  const flushWeight = legend.flushedVolumes.reduce(
    (sum, volume, index) => sum + volume * (legend.filamentDensities[index] ?? 0) * 0.001,
    0,
  );
  const curWeight = Math.trunc(flushWeight);
  const curChanges = legend.stats.totalFilamentChanges;
  const nonOptimal = (plateGrouping?.mode ?? "Auto For Flush") !== "Auto For Flush";
  const showSingle = !nonOptimal && curChanges > 0;
  const chip = (filament: number) => {
    const type = types[filament] ?? "";
    const color = colours[filament] ?? "#888888";
    return (
      <li key={filament} className="filament-group-item" data-filament={filament + 1}>
        <span className="filament-group-swatch" style={{ background: color }}>
          {filament + 1}
        </span>
        <span>{displayType(type, support[filament] ?? false)}</span>
      </li>
    );
  };
  const optimal = async () => {
    setConfirming(false);
    const plate = plateGrouping?.plate ?? currentPlate;
    const input = await readPlateGrouping(plate);
    await writePlateGrouping(input, "Auto For Flush", input.maps);
    void slicePlate();
  };
  return (
    <section className="legend-filament-grouping" data-testid="filament-grouping" aria-label="Filament Grouping">
      <h4 className="legend-title">Filament Grouping</h4>
      <div className="filament-group-nozzles">
        <div>
          <div className="filament-group-heading">Left nozzle</div>
          <ul className="filament-group-list">{filaments(1).map(chip)}</ul>
        </div>
        <div>
          <div className="filament-group-heading">Right nozzle</div>
          <ul className="filament-group-list">{filaments(2).map(chip)}</ul>
        </div>
      </div>
      <p className="filament-group-guidance">Please place filaments on the printer based on grouping result.</p>
      {nonOptimal ? (
        <div className="filament-group-tips">
          <p>Tips:</p>
          <p>Current grouping of slice result is not optimal.</p>
          <p>{`Increase ${curWeight} filament and ${curChanges} changes compared to optimal grouping.`}</p>
        </div>
      ) : (
        showSingle && (
          <p className="filament-group-tips">{`Save ${curWeight} filament and ${curChanges} changes compared to a printer with one nozzle.`}</p>
        )
      )}
      <div className="filament-group-actions">
        <a
          className="button filament-group-guide"
          href="https://e.bambulab.com/t?c=mOkvsXkJ9pldGYp9"
          target="_blank"
          rel="noreferrer"
          aria-label="Wiki Guide"
          title="Wiki Guide"
        >
          ?
        </a>
        {nonOptimal && (
          <button type="button" className="link-button" onClick={() => setConfirming(true)}>
            Set to Optimal
          </button>
        )}
        <button
          type="button"
          className="link-button"
          onClick={() => {
            void openPlateGroupingDialog(currentPlate, true);
          }}
        >
          Regroup filament
        </button>
      </div>
      {confirming && (
        <dialog open className="dialog" aria-label="Optimal filament grouping">
          <div className="dialog-body">
            Automatically re-slice according to the optimal filament grouping, and the grouping results will be
            displayed after slicing.
          </div>
          <footer className="dialog-footer">
            <button type="button" className="button" onClick={() => setConfirming(false)}>
              Cancel
            </button>
            <button type="button" className="button primary" onClick={() => void optimal()}>
              OK
            </button>
          </footer>
        </dialog>
      )}
    </section>
  );
}
