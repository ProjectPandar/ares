import { lazy, type ReactNode, Suspense } from "react";
import type { ColorRange, ExtrusionRole, MoveType, Toolpaths } from "@ares-slicer/wasm";
import { EXTRUSION_ROLES, MOVE_TYPES } from "@ares-slicer/wasm";
import { useApp, type PreviewView } from "../state/store";
import { toggleGcodeWindow } from "../state/previewActions";
import { css, RangeRows, VIEW_TYPE_ITEMS, VIEW_TYPE_TITLES } from "./LegendRange";
import { CustomGCodeRows } from "./LegendCustomGCode";
import { EstimationBrief, EstimationRows } from "./LegendEstimation";
import { LegendFilamentGrouping } from "./LegendFilamentGrouping";
import { SummaryRows } from "./LegendSummary";
import { featureOptionCells, formatPercent, roleUsageCells } from "./legendRows";
import { shortTime, timeDhms } from "./toolPositionFormat";

const FilamentRows = lazy(() => import("./LegendFilament"));

/** `ExtrusionEntity::role_to_string` (`ExtrusionEntity.cpp:583`). */
const ROLE_LABELS: Record<ExtrusionRole, string> = {
  None: "Undefined",
  Perimeter: "Inner wall",
  ExternalPerimeter: "Outer wall",
  OverhangPerimeter: "Overhang wall",
  InternalInfill: "Sparse infill",
  SolidInfill: "Internal solid infill",
  TopSolidInfill: "Top surface",
  Ironing: "Ironing",
  BridgeInfill: "Bridge",
  GapFill: "Gap infill",
  Skirt: "Skirt",
  SupportMaterial: "Support",
  SupportMaterialInterface: "Support interface",
  WipeTower: "Prime tower",
  Custom: "Custom",
  BottomSurface: "Bottom surface",
  InternalBridgeInfill: "Internal Bridge",
  Brim: "Brim",
  SupportTransition: "Support transition",
  Mixed: "Multiple",
};

/**
 * `append_option_item` rows by `EOptionType` name: label (`GCodeViewer.cpp:4784-4807`)
 * and the move type whose stats it shows. Other options get no row.
 */
const OPTION_ROWS: Record<string, { label: string; moves?: MoveType }> = {
  Travels: { label: "Travel" },
  Wipes: { label: "Wipe", moves: "Wipe" },
  Retractions: { label: "Retract", moves: "Retract" },
  Unretractions: { label: "Unretract", moves: "Unretract" },
  Seams: { label: "Seams", moves: "Seam" },
  ToolChanges: { label: "Filament changes", moves: "ToolChange" },
};

const TRAVEL_ROW_VIEWS = new Set(["Speed", "ActualSpeed", "Acceleration", "Jerk"]);

/**
 * Feature Type Time and % cells of `time` against `total` (`GCodeViewer.cpp:3410-3418,
 * 3644-3649, 3659-3663`): no time when 0, `"0"`, `"<0.1"` up to 0.1%, else `%.1f`.
 */
function TimeCells({ time, total }: { time: number; total: number }) {
  const percent = total > 0 ? Math.fround(time / total) : 0;
  return (
    <>
      <span className="legend-time">{time > 0 ? shortTime(timeDhms(time)) : ""}</span>
      <span className="legend-percent">{formatPercent(percent)}</span>
    </>
  );
}

/**
 * GCodeViewer legend (`GCodeViewer::render_legend`) in the slicing result window: the view type combo, then
 * the feature type view rows and options (`GCodeViewer.cpp:4599-4624,4722-4806`), the range views and the
 * Filament view (`:5086-5106,5614-5622`). The collapsed line and the estimation follow it.
 */
export function Legend({
  options,
  toolpaths,
  range,
  view,
  onChange,
  summary,
  folded,
  onFold,
}: {
  options: number[];
  toolpaths: Toolpaths;
  /** Color range of `view.viewType`, once the engine has computed it. */
  range: ColorRange | null;
  view: PreviewView;
  onChange: (patch: Partial<PreviewView>) => void;
  /** The G-code section of the slicing result, beside the estimation. */
  summary: ReactNode;
  folded: boolean;
  onFold: (folded: boolean) => void;
}) {
  const useInches = useApp((state) => state.useInches);
  const gcodeWindow = useApp((state) => state.gcodeWindow);
  const { optionTypes, moveTypeCounts, roleColors, optionColors, viewTypes, extrusionRoles, extrusionRoleTimes } =
    toolpaths;
  const stats = toolpaths.filamentLegend.stats;
  const total = toolpaths.estimation.time > 0 ? toolpaths.estimation.time : toolpaths.estimatedTime;
  const optionRow = (id: number, full: boolean) => {
    const name = optionTypes[id];
    const row = OPTION_ROWS[name];
    if (!row) return [];
    const visible = ((view.visibleOptions >> id) & 1) === 1;
    const moveIndex = row.moves ? MOVE_TYPES.indexOf(row.moves) : -1;
    const cells = full
      ? featureOptionCells(
          name,
          stats,
          total,
          moveIndex >= 0 ? moveTypeCounts[moveIndex] : 0,
          toolpaths.travelsTime,
          useInches,
        )
      : null;
    return [
      <li key={name}>
        <button
          className={visible ? "legend-row" : "legend-row off"}
          aria-pressed={visible}
          data-option={name}
          onClick={() => onChange({ visibleOptions: view.visibleOptions ^ (1 << id) })}
        >
          <span className="legend-swatch" style={{ background: css(optionColors.subarray(3 * id, 3 * id + 3)) }} />
          <span className="legend-label">{row.label}</span>
          {cells && (
            <>
              <span className="legend-time">{cells.time}</span>
              <span className="legend-percent">{cells.percent}</span>
              <span className={cells.distance ? "legend-usage" : "legend-usage legend-count"}>{cells.usage[0]}</span>
              <span className={cells.distance ? "legend-usage legend-count" : "legend-usage"}>{cells.usage[1]}</span>
            </>
          )}
          <span className="legend-check" aria-hidden="true" />
        </button>
      </li>,
    ];
  };
  const item = VIEW_TYPE_ITEMS.find(({ view: type }) => type === view.viewType);
  const featureType = view.viewType === "FeatureType";
  return (
    <>
      <div className="legend" data-testid="legend">
        <div className="legend-scheme">
          <button
            type="button"
            className="slice-result-collapse"
            aria-expanded={!folded}
            aria-label={folded ? "Expand slicing result" : "Collapse slicing result"}
            title={folded ? "Expand" : "Collapse"}
            onClick={() => onFold(!folded)}
          >
            <svg
              width="14"
              height="14"
              viewBox="0 0 16 16"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.5"
              strokeLinecap="round"
              strokeLinejoin="round"
              aria-hidden="true"
            >
              <path d="M3.5 10l4.5-4.5 4.5 4.5" />
            </svg>
          </button>
          <button
            type="button"
            className="slice-result-gcode-toggle"
            aria-label={gcodeWindow ? "Hide G-code window" : "Show G-code window"}
            title={gcodeWindow ? "Hide G-code window" : "Show G-code window"}
            onClick={toggleGcodeWindow}
          >
            G
          </button>
          <span>Color Scheme</span>
          <select
            className="legend-view"
            data-testid="view-type"
            aria-label="View type"
            value={view.viewType}
            onChange={(event) => {
              onFold(false);
              onChange({ viewType: event.target.value });
            }}
          >
            {VIEW_TYPE_ITEMS.filter(({ view: type }) => viewTypes.includes(type)).map(({ view: type, label }) => (
              <option key={type} value={type}>
                {label}
              </option>
            ))}
          </select>
        </div>
        {view.viewType === "ColorPrint" ? (
          <Suspense fallback={<p role="status">Loading filament legend…</p>}>
            <FilamentRows legend={toolpaths.filamentLegend} estimation={toolpaths.estimation} useInches={useInches} />
          </Suspense>
        ) : view.viewType === "Summary" ? (
          <SummaryRows estimation={toolpaths.estimation} useInches={useInches} />
        ) : !featureType ? (
          <>
            {VIEW_TYPE_TITLES[view.viewType] && <h4 className="legend-title">{VIEW_TYPE_TITLES[view.viewType]}</h4>}
            {range && item?.decimals !== undefined && <RangeRows range={range} decimals={item.decimals} />}
            {TRAVEL_ROW_VIEWS.has(view.viewType) && (
              <>
                <div className="legend-header legend-options-header" aria-hidden="true">
                  <span>Options</span>
                </div>
                <ul className="legend-list legend-options">{optionRow(optionTypes.indexOf("Travels"), false)}</ul>
              </>
            )}
          </>
        ) : (
          <>
            <div className="legend-header" aria-hidden="true">
              <span>Line Type</span>
              <span>Time</span>
              <span>%</span>
              <span>Usage</span>
            </div>
            <ul className="legend-list legend-roles legend-metrics">
              {Array.from(extrusionRoles, (id, index) => {
                const hidden = (view.hiddenRoles >> id) & 1;
                const usage = roleUsageCells(id, stats, useInches);
                return (
                  <li key={id}>
                    <button
                      className={hidden ? "legend-row off" : "legend-row"}
                      aria-pressed={!hidden}
                      onClick={() => onChange({ hiddenRoles: view.hiddenRoles ^ (1 << id) })}
                    >
                      <span
                        className="legend-swatch"
                        style={{ background: css(roleColors.subarray(3 * id, 3 * id + 3)) }}
                      />
                      <span className="legend-label">{ROLE_LABELS[EXTRUSION_ROLES[id]]}</span>
                      <TimeCells time={extrusionRoleTimes[index]} total={total} />
                      <span className="legend-usage">{usage[0]}</span>
                      <span className="legend-usage">{usage[1]}</span>
                      <span className="legend-check-slot" aria-hidden="true" />
                    </button>
                  </li>
                );
              })}
              {options.flatMap((id) => optionRow(id, true))}
            </ul>
          </>
        )}
        <CustomGCodeRows rows={toolpaths.customGcodeOverview} />
      </div>
      <EstimationBrief estimation={toolpaths.estimation} featureType={featureType} useInches={useInches} />
      <div className="slice-result-stats">
        {summary}
        <EstimationRows
          estimation={toolpaths.estimation}
          legend={toolpaths.filamentLegend}
          featureType={featureType}
          useInches={useInches}
        />
        {view.viewType === "ColorPrint" && (
          <div className="legend-options-block">
            <div className="legend-header legend-options-header" aria-hidden="true">
              <span>Options</span>
            </div>
            <ul className="legend-list legend-options">{options.flatMap((id) => optionRow(id, false))}</ul>
          </div>
        )}
      </div>
      <LegendFilamentGrouping toolpaths={toolpaths} viewType={view.viewType} />
    </>
  );
}
