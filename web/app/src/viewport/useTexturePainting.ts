import type { Scene } from "@ares-slicer/wasm";
import { useEffect, useRef } from "react";
import {
  paintTexturePress,
  releaseTexturePaint,
  textureErasing,
  useTextureBrush,
  useTexturePanel,
} from "../state/textureDisplacement";
import { showToolError } from "../state/toolError";
import { useApp } from "../state/store";
import type { PaintPressTarget } from "./paintedVolumes";
import type { Viewport } from "./Viewport";

const paintTimestamp = (scene: Scene | null, object: number, volume: number, slot: number) =>
  scene?.objects.find(({ id }) => id === object)?.volumes.find(({ id }) => id === volume)?.texturePaintTimestamps?.[
    slot
  ];

/**
 * Draws texture-displacement paint on the active layer slot and sends the brush presses to the plater.
 */
export function useTexturePainting(viewport: Viewport | null, scene: Scene | null, active = true) {
  const plater = useApp((state) => state.plater);
  const brush = useTextureBrush();
  const activeSlot = useTexturePanel((state) => state.activeSlot);
  const hover = useRef<PaintPressTarget | null>(null);
  useEffect(() => {
    if (!viewport || !active) {
      viewport?.setPaintCursor(null, null, 1);
      return;
    }
    const update = () => {
      viewport.setPaintCursor(
        brush.tool === "circle" ? "circle" : "sphere",
        hover.current?.world ?? null,
        brush.radius,
      );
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
  }, [viewport, active, brush.tool, brush.radius]);
  useEffect(() => {
    if (!viewport || !plater || !scene || !active) return;
    let cancelled = false;
    const slot = activeSlot;
    for (const object of scene.objects) {
      for (const volume of object.volumes) {
        if (volume.type !== "ModelPart") continue;
        const timestamp = volume.texturePaintTimestamps?.[slot] ?? 0;
        if (viewport.painted.timestamp(object.id, volume.id, "texture") === timestamp) continue;
        if (!timestamp) {
          viewport.painted.set(object.id, volume.id, "texture", null);
          continue;
        }
        void plater
          .paintedFacets(object.id, volume.id, "texture", slot)
          .then((facets) => {
            const state = useApp.getState();
            if (
              !cancelled &&
              state.plater === plater &&
              paintTimestamp(state.scene, object.id, volume.id, slot) === facets.timestamp
            )
              viewport.painted.set(object.id, volume.id, "texture", facets);
          })
          .catch((error) => {
            if (!cancelled) showToolError(error);
          });
      }
    }
    return () => {
      cancelled = true;
    };
  }, [viewport, plater, scene, active, activeSlot]);
  useEffect(() => {
    const offPress = viewport?.painted.handlePress(async (target) => {
      try {
        const started = performance.now();
        const steps = await paintTexturePress(target);
        const elapsed = performance.now() - started;
        useTexturePanel.setState((state) => ({ paintWaitMs: Math.max(state.paintWaitMs, elapsed) }));
        for (const step of steps ?? []) viewport.painted.set(target.object, step.volume, "texture", step);
      } catch (error) {
        showToolError(error);
      }
    });
    const offRelease = viewport?.painted.handleRelease(async (targets) => {
      const first = targets[0];
      if (!first) return;
      try {
        await releaseTexturePaint(first.object, textureErasing(first));
      } catch (error) {
        showToolError(error);
      }
    });
    return () => {
      offPress?.();
      offRelease?.();
    };
  }, [viewport]);
}
