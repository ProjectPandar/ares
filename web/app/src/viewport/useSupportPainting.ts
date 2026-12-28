import type { Scene } from "@ares-slicer/wasm";
import { useEffect } from "react";
import { useApp } from "../state/store";
import type { Viewport } from "./Viewport";

const paintTimestamp = (scene: Scene | null, object: number, volume: number) =>
  scene?.objects.find(({ id }) => id === object)?.volumes.find(({ id }) => id === volume)?.paintTimestamps.support;

/**
 * Draws each model part's Support Painting, fetching its facets when its timestamp differs from the drawn one, and
 * sends Support Painting's presses to the plater.
 */
export function useSupportPainting(viewport: Viewport | null, scene: Scene | null) {
  const plater = useApp((state) => state.plater);
  useEffect(() => {
    if (!viewport || !plater || !scene) return;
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
            if (state.plater === plater && paintTimestamp(state.scene, object.id, volume.id) === facets.timestamp)
              viewport.painted.set(object.id, volume.id, "support", facets);
          })
          .catch(() => undefined);
      }
    }
  }, [viewport, plater, scene]);
}
