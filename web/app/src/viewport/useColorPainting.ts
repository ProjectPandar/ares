import type { Scene } from "@ares-slicer/wasm";
import { useEffect, useRef } from "react";
import { useColorBrush, paintPress } from "../state/colorPainting";
import { applyLayout } from "../state/plates";
import { paintSupportPress, useSupportBrush } from "../state/supportPainting";
import { useApp } from "../state/store";
import { takeSnapshot } from "../state/undoRedo";
import type { PaintPressTarget } from "./paintedVolumes";
import type { Viewport } from "./Viewport";

const paintTimestamp = (scene: Scene | null, object: number, volume: number) =>
  scene?.objects.find(({ id }) => id === object)?.volumes.find(({ id }) => id === volume)?.paintTimestamps.color;

/**
 * Draws each model part's Color Painting, fetching its facets when its timestamp differs from the drawn one, as
 * GLVolume::simple_render rebuilds its models on a timestamp change (3DScene.cpp:708-790), and sends the gizmo's
 * presses to the plater.
 */
export function useColorPainting(viewport: Viewport | null, scene: Scene | null, active = true) {
  const plater = useApp((state) => state.plater);
  const supportBrush = useSupportBrush();
  const hover = useRef<PaintPressTarget | null>(null);
  useEffect(() => {
    if (!viewport || !active || viewport.painted.active !== "support") {
      viewport?.setPaintCursor(null, null, 1);
      return;
    }
    const update = () => {
      const shape = supportBrush.tool === "circle" ? "circle" : supportBrush.tool === "sphere" ? "sphere" : null;
      viewport.setPaintCursor(shape, hover.current?.world ?? null, supportBrush.radius);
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
  }, [viewport, active, supportBrush.tool, supportBrush.radius]);
  useEffect(() => {
    if (!viewport || !plater || !scene) return;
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
            if (state.plater === plater && paintTimestamp(state.scene, object.id, volume.id) === facets.timestamp)
              viewport.painted.set(object.id, volume.id, "color", facets);
          })
          .catch(() => undefined);
      }
    }
  }, [viewport, plater, scene]);
  useEffect(() => {
    const release = async (targets: PaintPressTarget[]) => {
      if (!viewport) return;
      const state = useApp.getState();
      const first = targets[0];
      if (!state.plater || !first) return;
      const channel = viewport.painted.active;
      if (channel === "support" && useSupportBrush.getState().tool === "gapFill") return;
      if (channel === "color" && useColorBrush.getState().tool === "gapFill") return;
      const name =
        channel === "support"
          ? first.erase
            ? "Unselect all"
            : first.button === 2
              ? "Block supports"
              : "Enforce supports"
          : first.erase
            ? "Remove painted color"
            : `Painted using: Filament ${useColorBrush.getState().filament - 1}`;
      takeSnapshot(name);
      try {
        let layout;
        for (const target of targets) {
          layout = await state.plater.releasePaint(target.object, target.volume, channel);
        }
        if (layout && useApp.getState().plater === state.plater) applyLayout(layout, state.currentPlate);
      } catch {
        // Keep the snapshot so the failed stroke can be undone.
      }
    };
    const offPress = viewport?.painted.handlePress(async (target) => {
      try {
        const step = viewport.painted.active === "support" ? await paintSupportPress(target) : await paintPress(target);
        if (step) viewport.painted.set(target.object, step.volume, viewport.painted.active, step);
      } catch {
        // The stroke error surfaces when the release commits.
      }
    });
    const offRelease = viewport?.painted.handleRelease((targets) => release(targets));
    return () => {
      offPress?.();
      offRelease?.();
    };
  }, [viewport]);
}
