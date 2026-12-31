import { useEffect, useState } from "react";
import type { AllPlatesStats as AllPlatesStatsResult } from "@ares-slicer/wasm";
import { css } from "./LegendRange";
import { slicer } from "../state/slicer";
import { useApp } from "../state/store";
import "./filament.css";

interface StatsState {
  plateSlices: unknown;
  nonempty: readonly number[];
  stats?: AllPlatesStatsResult;
  error?: string;
}

/**
 * `GCodeViewer::render_all_plates_stats` (`GCodeViewer.cpp:3452-3760`): the
 * engine computes the sums and formatted cells; this view only renders them.
 */
export function AllPlatesStats({ nonempty }: { nonempty: readonly number[] }) {
  const plateSlices = useApp((state) => state.plateSlices);
  const useInches = useApp((state) => state.useInches);
  const [state, setState] = useState<StatsState | null>(null);
  useEffect(() => {
    let stale = false;
    const inputs = nonempty.flatMap((index) => {
      const slice = plateSlices[index];
      const toolpaths = slice?.toolpaths;
      if (!toolpaths) return [];
      const legend = toolpaths.filamentLegend;
      return [
        {
          modelVolumes: legend.modelVolumes,
          supportVolumes: legend.supportVolumes,
          flushedVolumes: legend.flushedVolumes,
          towerVolumes: legend.towerVolumes,
          diameters: legend.filamentDiameters,
          densities: legend.filamentDensities,
          colors: legend.filamentColors,
          extruders: legend.rows.map((row) => row.extruderId),
          time: toolpaths.estimation.time,
          cost: toolpaths.estimation.totalCost,
        },
      ];
    });
    slicer.allPlatesStats(inputs, useInches).then(
      (stats) => {
        if (!stale) setState({ plateSlices, nonempty, stats });
      },
      (reason: unknown) => {
        if (!stale)
          setState({ plateSlices, nonempty, error: reason instanceof Error ? reason.message : String(reason) });
      },
    );
    return () => {
      stale = true;
    };
  }, [plateSlices, nonempty, useInches]);
  const current = state?.plateSlices === plateSlices && state.nonempty === nonempty ? state : null;
  return (
    <section
      className="all-plates-stats"
      role="dialog"
      aria-label="Statistics of All Plates"
      data-testid="all-plates-stats"
    >
      {current?.error !== undefined ? (
        <div role="alert" className="all-plates-stats-error">
          Statistics of All Plates failed: {current.error}
        </div>
      ) : current?.stats === undefined ? (
        <p role="status">Loading statistics…</p>
      ) : (
        <>
          <table className="filament-legend" aria-label="Statistics of All Plates">
            <thead>
              <tr>
                {current.stats.columns.map((column) => (
                  <th scope="col" key={column}>
                    {column}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {current.stats.rows.map((row) => (
                <tr key={row.extruderId}>
                  {row.cells.map((cell, index) => (
                    <td key={index}>
                      {index === 0 && (
                        <span className="legend-swatch" style={{ background: css(row.color) }} aria-hidden="true" />
                      )}
                      {cell}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
          <div className="all-plates-total">
            <h2>Total estimation</h2>
            <div>Total time: {current.stats.totalTime}</div>
            <div>Total cost: {current.stats.totalCost}</div>
          </div>
        </>
      )}
    </section>
  );
}
