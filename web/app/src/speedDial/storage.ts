import { saveConfig, storedConfig } from "../state/persistence";
import { DEFAULT_SPEED_DIAL, type SpeedDialConfig, type SpeedDialStats } from "./config";

export function readSpeedDialConfig(): SpeedDialConfig {
  return storedConfig.speedDial ?? { ...DEFAULT_SPEED_DIAL, favourites: [], stats: {} };
}

export function updateSpeedDialConfig(patch: Partial<SpeedDialConfig>): SpeedDialConfig {
  const next = { ...readSpeedDialConfig(), ...patch };
  saveConfig({ speedDial: next });
  return next;
}

export function speedDialEnabled(): boolean {
  return readSpeedDialConfig().enabled;
}

export function recordActionRun(id: string, nowSeconds = Math.floor(Date.now() / 1000)): SpeedDialConfig {
  const current = readSpeedDialConfig();
  const previous: SpeedDialStats = current.stats[id] ?? { count: 0, last: 0 };
  return updateSpeedDialConfig({
    stats: { ...current.stats, [id]: { count: previous.count + 1, last: nowSeconds } },
  });
}
