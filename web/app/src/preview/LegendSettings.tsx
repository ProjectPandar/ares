// Legend Settings block of an opened `.gcode` file (`GCodeViewer.cpp:5359-5416`).
import { useApp } from "../state/store";

export function LegendSettings({ viewType }: { viewType: string }) {
  const slice = useApp((state) => state.slice);
  if (slice.status !== "done" || !slice.onlyGcode || viewType !== "FeatureType") return null;
  const ids = slice.settingsIds;
  const hasSettings =
    ids.printer.length > 0 ||
    ids.print.length > 0 ||
    (ids.filament.length > 0 && ids.filament.every((value) => value.length > 0));
  if (!hasSettings) return null;
  const used = [...new Set(slice.toolpaths?.filamentLegend.rows.map((row) => row.extruderId) ?? [])].sort(
    (a, b) => a - b,
  );
  return (
    <section className="legend-settings" data-testid="legend-settings" aria-label="Settings">
      <h4 className="legend-title">Settings</h4>
      <dl>
        {ids.printer && (
          <div>
            <dt>Printer:</dt>
            <dd>{ids.printer}</dd>
          </div>
        )}
        {ids.print && (
          <div>
            <dt>Print settings:</dt>
            <dd>{ids.print}</dd>
          </div>
        )}
        {ids.filament.length > 0 &&
          used.map((index) =>
            index < ids.filament.length && ids.filament[index] ? (
              <div key={index}>
                <dt>{used.length === 1 ? "Filament:" : `Filament ${index + 1}:`}</dt>
                <dd>{ids.filament[index]}</dd>
              </div>
            ) : null,
          )}
      </dl>
    </section>
  );
}
