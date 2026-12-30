import type { ConfigOverrides, PlaterSession, ProjectSettings, Scene } from "@ares-slicer/wasm";
import { loadArrangeSettings } from "./arrange";
import { applyLayoutKeepingSlices } from "./plates";
import { presetCatalog } from "./presetCatalog";
import { overrideTokens, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";

import { type PresetSelection, useApp } from "./store";

const appliedPrinters = new WeakMap<PlaterSession, string>();
/** Sessions told to hold the settings of a selection instead of the opened project's own. */
const composedSessions = new WeakSet<PlaterSession>();
/** Sessions whose applied bed hasn't reached the store yet (a stale answer or a scene refresh). */
const unshownBeds = new WeakSet<PlaterSession>();

function printerOf(settings: ProjectSettings | null | undefined): string {
  return String(settings?.printer?.printer_settings_id ?? settings?.project?.printer_settings_id ?? "");
}

let applying: Promise<void> = Promise.resolve();

/** Settles once the open session holds the settings of the latest selection. */
export async function sessionConfigApplied(): Promise<void> {
  const latest = applying;
  await latest;
  if (latest !== applying) await sessionConfigApplied();
}

/**
 * `Plater::on_config_change` for an open session: compose the selected presets and drafts once, or
 * without a selection the opened project's own, take over the settings, and refresh the whole scene
 * only when a bed key changed. The change itself invalidated the older slices; one started since is
 * of the new settings and stays.
 */
export function applySessionConfig(
  plater: PlaterSession,
  scene: Scene,
  selection: PresetSelection | null,
  overrides: ConfigOverrides,
  isCurrent: () => boolean,
): Promise<void> {
  const applied = applyConfig(plater, scene, selection, overrides, isCurrent);
  applying = applied.catch(() => undefined);
  return applied;
}

async function applyConfig(
  plater: PlaterSession,
  scene: Scene,
  selection: PresetSelection | null,
  overrides: ConfigOverrides,
  isCurrent: () => boolean,
): Promise<void> {
  const openedOverrides = selection
    ? undefined
    : Object.keys(overrides).length > 0
      ? await overrideTokens(overrides)
      : undefined;
  const { profiles, request } = selection
    ? await profileSliceRequest(scene, selection, useApp.getState().processDraft)
    : {
        profiles: FROM_PROJECT,
        request: { seed: 0, placement: "none" as const, ...(openedOverrides ? { overrides: openedOverrides } : {}) },
      };
  if (!isCurrent()) return;
  const catalog = await presetCatalog();
  if (selection || openedOverrides) composedSessions.add(plater);
  else if (!composedSessions.delete(plater)) return;
  const printer = selection?.printer ?? printerOf(scene.settings);
  const before = useApp.getState();
  const previousPrinter = appliedPrinters.get(plater) ?? printerOf(before.sessionSettings ?? scene.settings);
  const previousKey = before.arrange?.model.key;
  const { bedChanged, layout } = await plater.applyConfigChange(catalog, profiles, request);
  if (bedChanged) unshownBeds.add(plater);
  if (!isCurrent()) return;
  appliedPrinters.set(plater, printer);
  if (unshownBeds.has(plater)) {
    const refreshed = await plater.scene();
    if (!isCurrent()) return;
    useApp.setState(({ currentPlate }) => ({
      scene: { ...refreshed, format: scene.format, settings: scene.settings },
      sessionSettings: refreshed.settings ?? null,
      currentPlate: Math.min(currentPlate, Math.max(0, refreshed.plates.length - 1)),
    }));
    unshownBeds.delete(plater);
  } else applyLayoutKeepingSlices(layout, useApp.getState().currentPlate);
  const model = await plater.arrangeSettings();
  if (!isCurrent()) return;
  const keyChanged = before.arrange === null || model.key !== previousKey;
  if (printer !== previousPrinter || keyChanged) await loadArrangeSettings(plater);
}
