import type { PaintChannel, Scene } from "@ares-slicer/wasm";
import { useEffect, useRef } from "react";
import { useColorBrush, paintPress } from "../state/colorPainting";
import { slotColours } from "../state/filamentColours";
import { paintFuzzyPress, useFuzzyBrush } from "../state/fuzzyPainting";
import { applyLayout } from "../state/plates";
import { paintSeamPress, useSeamBrush } from "../state/seamPainting";
import { paintSupportPress, useSupportBrush } from "../state/supportPainting";
import { showToolError } from "../state/toolError";
import { useApp } from "../state/store";
import { takeSnapshot } from "../state/undoRedo";
import type { PaintPressTarget } from "./paintedVolumes";
import type { Viewport } from "./Viewport";

const paintTimestamp = (scene: Scene | null, object: number, volume: number, channel: PaintChannel) =>
  scene?.objects.find(({ id }) => id === object)?.volumes.find(({ id }) => id === volume)?.paintTimestamps[channel];

/**
 * Draws each model part's Color Painting, fetching its facets when its timestamp differs from the drawn one, as
 * GLVolume::simple_render rebuilds its models on a timestamp change (3DScene.cpp:708-790), and sends the gizmo's
 * presses to the plater.
 */
export function useColorPainting(
  viewport: Viewport | null,
  scene: Scene | null,
  active = true,
  channel: PaintChannel = "color",
) {
  const plater = useApp((state) => state.plater);
  const colorBrush = useColorBrush();
  const supportBrush = useSupportBrush();
  const seamBrush = useSeamBrush();
  const fuzzyBrush = useFuzzyBrush();
  const hover = useRef<PaintPressTarget | null>(null);
  useEffect(() => {
    if (!viewport || !active) {
      viewport?.setPaintCursor(null, null, 1);
      return;
    }
    const update = () => {
      let shape: "circle" | "sphere" | null = null;
      let radius = 1;
      let color: string | undefined;
      if (channel === "color") {
        shape = colorBrush.tool === "circle" ? "circle" : colorBrush.tool === "sphere" ? "sphere" : null;
        radius = colorBrush.radius;
        const state = useApp.getState();
        const swatches = slotColours(state.presetSelection, scene?.settings ?? null, scene?.filamentSlots);
        color = swatches[colorBrush.filament - 1]?.primary;
      } else if (channel === "support") {
        shape = supportBrush.tool === "circle" ? "circle" : supportBrush.tool === "sphere" ? "sphere" : null;
        radius = supportBrush.radius;
      } else if (channel === "seam") {
        shape = seamBrush.tool;
        radius = seamBrush.radius;
      } else if (channel === "fuzzy") {
        shape = fuzzyBrush.tool === "circle" ? "circle" : fuzzyBrush.tool === "sphere" ? "sphere" : null;
        radius = fuzzyBrush.radius;
      }
      viewport.setPaintCursor(shape, hover.current?.world ?? null, radius, color);
    };
    update();
    const offHover = viewport.painted.handleHover((target) => {
      hover.current = target;
      update();
    });
    return () => {
      offHover();
      viewport.setPaintCursor(null, null, 1);
    };
  }, [
    viewport,
    active,
    channel,
    colorBrush.tool,
    colorBrush.radius,
    colorBrush.filament,
    scene,
    supportBrush.tool,
    supportBrush.radius,
    seamBrush.tool,
    seamBrush.radius,
    fuzzyBrush.tool,
    fuzzyBrush.radius,
  ]);
  useEffect(() => {
    if (!viewport || !plater || !scene) return;
    let cancelled = false;
    for (const object of scene.objects) {
      for (const volume of object.volumes) {
        if (
          volume.type !== "ModelPart" ||
          viewport.painted.timestamp(object.id, volume.id, "color") === volume.paintTimestamps.color
        )
          continue;
        if (!volume.paintTimestamps.color) {
          viewport.painted.set(object.id, volume.id, "color", null);
          continue;
        }
        void plater
          .paintedFacets(object.id, volume.id, "color")
          .then((facets) => {
            const state = useApp.getState();
            if (
              !cancelled &&
              state.plater === plater &&
              paintTimestamp(state.scene, object.id, volume.id, "color") === facets.timestamp
            )
              viewport.painted.set(object.id, volume.id, "color", facets);
          })
          .catch((error) => {
            if (!cancelled) showToolError(error);
          });
      }
    }
    return () => {
      cancelled = true;
    };
  }, [viewport, plater, scene]);
  useEffect(() => {
    if (!viewport || !plater || !scene || (channel !== "seam" && channel !== "fuzzy")) return;
    let cancelled = false;
    for (const object of scene.objects) {
      for (const volume of object.volumes) {
        if (
          volume.type !== "ModelPart" ||
          viewport.painted.timestamp(object.id, volume.id, channel) === volume.paintTimestamps[channel]
        )
          continue;
        if (!volume.paintTimestamps[channel]) {
          viewport.painted.set(object.id, volume.id, channel, null);
          continue;
        }
        void plater
          .paintedFacets(object.id, volume.id, channel)
          .then((facets) => {
            const state = useApp.getState();
            if (
              !cancelled &&
              state.plater === plater &&
              paintTimestamp(state.scene, object.id, volume.id, channel) === facets.timestamp
            )
              viewport.painted.set(object.id, volume.id, channel, facets);
          })
          .catch((error) => {
            if (!cancelled) showToolError(error);
          });
      }
    }
    return () => {
      cancelled = true;
    };
  }, [viewport, plater, scene, channel]);
  useEffect(() => {
    const release = async (targets: PaintPressTarget[]) => {
      if (!viewport) return;
      const state = useApp.getState();
      const first = targets[0];
      if (!state.plater || !first) return;
      const activeChannel = viewport.painted.active;
      if (activeChannel === "support" && useSupportBrush.getState().tool === "gapFill") return;
      if (activeChannel === "color" && useColorBrush.getState().tool === "gapFill") return;
      const name =
        activeChannel === "support"
          ? first.erase
            ? "Unselect all"
            : first.button === 2
              ? "Block supports"
              : "Enforce supports"
          : activeChannel === "seam"
            ? first.erase
              ? "Remove selection"
              : first.button === 2
                ? "Block seam"
                : "Enforce seam"
            : activeChannel === "fuzzy"
              ? first.erase
                ? "Remove fuzzy skin"
                : "Add fuzzy skin"
              : first.erase
                ? "Remove painted color"
                : `Painted using: Filament ${useColorBrush.getState().filament - 1}`;
      takeSnapshot(name, true);
      try {
        const layout = await state.plater.releasePaint(first.object, activeChannel);
        const current = useApp.getState();
        if (current.plater === state.plater) applyLayout(layout, current.currentPlate);
      } catch (error) {
        // Keep the snapshot so the failed stroke can be undone.
        showToolError(error);
      }
    };
    if (!viewport || !active) return;
    const offPress = viewport?.painted.handlePress(async (target) => {
      try {
        const activeChannel = viewport.painted.active;
        const steps =
          activeChannel === "support"
            ? await paintSupportPress(target)
            : activeChannel === "seam"
              ? await paintSeamPress(target)
              : activeChannel === "fuzzy"
                ? await paintFuzzyPress(target)
                : await paintPress(target);
        for (const step of steps ?? []) viewport.painted.set(target.object, step.volume, activeChannel, step);
      } catch (error) {
        showToolError(error);
      }
    });
    const offRelease = viewport?.painted.handleRelease((targets) => release(targets));
    return () => {
      offPress?.();
      offRelease?.();
    };
  }, [viewport, active]);
}
