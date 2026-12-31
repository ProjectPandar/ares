import type { FilamentChangeStatsSet } from "@ares-slicer/wasm";

const EPSILON = 1e-4;

/** `number_format` (`GCodeViewer.cpp:3969-3976`). */
export function numberFormat(num: number): number {
  return num > 1000 ? Number(String(num).slice(0, 3)) : Math.trunc(num);
}

function changeWord(count: number): string {
  return count === 1 ? "change" : "changes";
}

export interface GroupingComparison {
  anyMoreToBest: boolean;
  anyLessToSingle: boolean;
  tip: string | null;
}

/** The two comparison sentences of `GCodeViewer.cpp:3983-4008`. */
export function groupingComparison(stats: FilamentChangeStatsSet): GroupingComparison {
  const deltaWeightToSingle = stats.single.filament_flush_weight - stats.curr.filament_flush_weight;
  const deltaChangeToSingle = stats.single.flush_filament_change_count - stats.curr.flush_filament_change_count;
  const deltaWeightToBest = stats.curr.filament_flush_weight - stats.best.filament_flush_weight;
  const deltaChangeToBest = stats.curr.flush_filament_change_count - stats.best.flush_filament_change_count;
  const anyLessToSingle = deltaWeightToSingle > EPSILON || deltaChangeToSingle > 0;
  const anyMoreToBest = deltaWeightToBest > EPSILON || deltaChangeToBest > 0;
  let tip: string | null = null;
  if (anyMoreToBest) {
    if (deltaWeightToBest >= 0 && deltaChangeToBest >= 0)
      tip = `Increase ${numberFormat(deltaWeightToBest)}g filament and ${deltaChangeToBest} ${changeWord(deltaChangeToBest)} compared to optimal grouping.`;
    else if (deltaWeightToBest >= 0 && deltaChangeToBest < 0)
      tip = `Increase ${numberFormat(deltaWeightToBest)}g filament and save ${Math.abs(deltaChangeToBest)} ${changeWord(Math.abs(deltaChangeToBest))} compared to optimal grouping.`;
    else
      tip = `Save ${numberFormat(Math.abs(deltaWeightToBest))}g filament and increase ${deltaChangeToBest} ${changeWord(deltaChangeToBest)} compared to optimal grouping.`;
  } else if (anyLessToSingle) {
    if (deltaWeightToSingle >= 0 && deltaChangeToSingle >= 0)
      tip = `Save ${numberFormat(deltaWeightToSingle)}g filament and ${deltaChangeToSingle} ${changeWord(deltaChangeToSingle)} compared to a printer with one nozzle.`;
    else if (deltaWeightToSingle >= 0 && deltaChangeToSingle < 0)
      tip = `Save ${numberFormat(deltaWeightToSingle)}g filament and increase ${Math.abs(deltaChangeToSingle)} ${changeWord(Math.abs(deltaChangeToSingle))} compared to a printer with one nozzle.`;
    else
      tip = `Increase ${numberFormat(Math.abs(deltaWeightToSingle))}g filament and save ${deltaChangeToSingle} ${changeWord(deltaChangeToSingle)} compared to a printer with one nozzle.`;
  }
  return { anyMoreToBest, anyLessToSingle, tip };
}
