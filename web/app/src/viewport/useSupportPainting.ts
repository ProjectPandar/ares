import type { Scene } from "@ares-slicer/wasm";
import { useEffect } from "react";
import { useSupportBrush } from "../state/supportPainting";
import { showToolError } from "../state/toolError";
import { useApp } from "../state/store";
import type { Viewport } from "./Viewport";

const paintTimestamp = (scene: Scene | null, object: number, volume: number) =>
  scene?.objects.find(({ id }) => id === object)?.volumes.find(({ id }) => id === volume)?.paintTimestamps.support;

/**
 * Draws each model part's Support Painting, fetching its facets when its timestamp differs from the drawn one, and
 * sends Support Painting's presses to the plater.
 */
export function useSupportPainting(viewport: Viewport | null, scene: Scene | null, active = true) {
  const plater = useApp((state) => state.plater);
  const selected = useApp((state) => state.selectedObject);
  const brush = useSupportBrush();
  useEffect(() => {
    if (!viewport || !active || !scene) {
      viewport?.setPaintSlope(null);
      return;
    }
    viewport.setPaintSlope(selected === null ? null : brush.highlightAngle);
    return () => viewport?.setPaintSlope(null);
  }, [viewport, active, brush.highlightAngle, scene, selected]);
  useEffect(() => {
    if (!viewport || !plater || !scene) return;
    let cancelled = false;
    for (const object of scene.objects) {
      for (const volume of object.volumes) {
        if (
          volume.type !== "ModelPart" ||
          viewport.painted.timestamp(object.id, volume.id, "support") === volume.paintTimestamps.support
        )
          continue;
        if (!volume.paintTimestamps.support) {
          viewport.painted.set(object.id, volume.id, "support", null);
          continue;
        }
        void plater
          .paintedFacets(object.id, volume.id, "support")
          .then((facets) => {
            const state = useApp.getState();
            if (
              !cancelled &&
              state.plater === plater &&
              paintTimestamp(state.scene, object.id, volume.id) === facets.timestamp
            )
              viewport.painted.set(object.id, volume.id, "support", facets);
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
}
