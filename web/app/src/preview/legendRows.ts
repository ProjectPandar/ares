import type { LegendStats } from "@ares-slicer/wasm";
import { IN_TO_MM } from "../state/units";
import { compactWeight, printf, shortTime, timeDhms } from "./toolPositionFormat";

/** `format_compact_count` (`GCodeViewer.cpp:4094-4116`). */
export function compactCount(value: number) {
  if (value < 1000) return String(value);
  const suffixes = ["", "K", "M", "B", "T", "P", "E"];
  let index = 0;
  let divisor = 1;
  while (index + 1 < suffixes.length && Math.floor(value / divisor) >= 1000) {
    divisor *= 1000;
    index++;
  }
  const tenths = Math.floor(((value % divisor) * 10) / divisor);
  return `${Math.floor(value / divisor)}${tenths ? `.${tenths}` : ""}${suffixes[index]}`;
}

/** `format_percent` (`GCodeViewer.cpp:4118-4125`). */
export function formatPercent(percent: number) {
  if (percent === 0) return "0";
  return percent > 0.001 ? printf(Math.fround(percent * 100), 1) : "<0.1";
}

/** `format_distance` (`GCodeViewer.cpp:4358-4368`). */
export function formatDistance(distance: number, useInches = false) {
  if (useInches) return `${printf(distance / IN_TO_MM, 2)}in`;
  return Math.abs(distance) < 1000 ? `${printf(distance, 0)}mm` : `${printf(distance / 1000, 2)}m`;
}

const MOVE_INDEX: Record<string, number> = {
  Retractions: 1,
  Unretractions: 2,
  Seams: 3,
  ToolChanges: 4,
  Travels: 8,
  Wipes: 9,
};

/** `option_stats` and `append_option_item_with_type` (`GCodeViewer.cpp:4724-4766`). */
export function featureOptionCells(
  option: string,
  stats: LegendStats,
  total: number,
  moveCount: number,
  travelTime = stats.moveTypeTimes[MOVE_INDEX.Travels],
  useInches = false,
) {
  if (option === "Travels") {
    const time = formatOptionTime(travelTime);
    const percent = total > 0 ? formatPercent(Math.fround(travelTime / total)) : "";
    const distance = formatDistance(stats.totalTravelDistance, useInches);
    const count = compactCount(stats.totalTravelMoves);
    return { time, percent, distance, count, usage: [distance, count] as [string, string] };
  }
  const index = MOVE_INDEX[option];
  if (index === undefined)
    return { time: "", percent: "", distance: "", count: "", usage: ["", ""] as [string, string] };
  const rawTime =
    option === "ToolChanges"
      ? Math.fround(
          Math.fround(stats.totalFilamentLoadTime + stats.totalFilamentUnloadTime) + stats.totalToolChangeTime,
        )
      : stats.moveTypeTimes[index];
  const time = formatOptionTime(rawTime);
  const percent = total > 0 ? formatPercent(Math.fround(rawTime / total)) : "";
  const seamDistance = Math.fround(stats.totalSeamGapDistance + stats.totalSeamScarfDistance);
  const distanceValue = option === "Seams" && seamDistance > 0 ? seamDistance : stats.moveTypeDistances[index];
  const hasDistance =
    option === "Wipes" || option === "Retractions" || option === "Unretractions" || option === "Seams";
  const distance = hasDistance ? formatDistance(distanceValue, useInches) : "";
  const count = compactCount(moveCount);
  return {
    time,
    percent,
    distance,
    count,
    usage: (hasDistance ? [distance, count] : [count, ""]) as [string, string],
  };
}

function formatOptionTime(time: number) {
  return time > 0 ? shortTime(timeDhms(time)) : "";
}

/** `used_filament_per_role` cells (`GCodeViewer.cpp:4370-4378,4606-4614`). */
export function roleUsageCells(roleId: number, stats: LegendStats, useInches = false): [string, string] {
  const usage = stats.roleUsages.find((item) => item.roleId === roleId);
  const meters = usage?.meters ?? 0;
  const grams = usage?.grams ?? 0;
  const length = useInches ? meters / (IN_TO_MM / 1000) : meters;
  return [`${printf(length, 2)}${useInches ? "in" : "m"}`, compactWeight(grams, useInches)];
}
