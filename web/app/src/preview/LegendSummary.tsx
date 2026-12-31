import type { Estimation } from "@ares-slicer/wasm";
import { IN_TO_MM } from "../state/units";
import { compactWeight, printf, shortTime, timeDhms } from "./toolPositionFormat";
import "./estimation.css";

/** `case EViewType::Summary` of `render_legend` (GCodeViewer.cpp:4003-4024), Normal mode, metric. */
export function SummaryRows({
  estimation: { totalUsedFilament, totalWeight, totalCost, time },
  useInches = false,
}: {
  estimation: Estimation;
  useInches?: boolean;
}) {
  const length = useInches ? totalUsedFilament / IN_TO_MM : totalUsedFilament / 1000;
  const rows = [
    // `koef` 1000.0 metric, in_to_mm imperial at :4501.
    ["Total", `${printf(length, 2)} ${useInches ? "in" : "m"} / ${compactWeight(totalWeight, useInches)}`],
    ["Cost", printf(totalCost, 2)],
    ["Total time", shortTime(timeDhms(time))],
  ];
  return (
    <section className="legend-summary" data-testid="legend-summary" aria-label="Summary">
      <dl>
        {rows.map(([label, value]) => (
          <div key={label}>
            <dt>{label}:</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}
