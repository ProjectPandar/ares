import type { Scene } from "@ares-slicer/wasm";
import { useEffect } from "react";
import { paintPress } from "../state/colorPainting";
import { paintSupportPress } from "../state/supportPainting";
import { useApp } from "../state/store";
import type { Viewport } from "./Viewport";

const paintTimestamp = (scene: Scene | null, object: number, volume: number) =>
  scene?.objects.find(({ id }) => id === object)?.volumes.find(({ id }) => id === volume)?.paintTimestamps.color;

/**
 * Draws each model part's Color Painting, fetching its facets when its timestamp differs from the drawn one, as
 * GLVolume::simple_render rebuilds its models on a timestamp change (3DScene.cpp:708-790), and sends the gizmo's
 * presses to the plater.
 */
export function useColorPainting(viewport: Viewport | null, scene: Scene | null) {
  const plater = useApp((state) => state.plater);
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
  useEffect(
    () =>
      viewport?.painted.handlePress((target) => {
        if (viewport.painted.active === "support") void paintSupportPress(target);
        else void paintPress(target);
      }),
    [viewport],
  );
}
