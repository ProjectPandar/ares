import type { Scene } from "@ares-slicer/wasm";
import { useEffect, useRef, type RefObject } from "react";
import { showToolError } from "../state/toolError";

export type SceneReloadResult = "loaded" | "missing" | "skipped";

/** Reloads an open Emboss/SVG window from the scene after undo, redo or another model edit. */
export function useEmbossSceneReload<T>({
  scene,
  ready,
  targetRef,
  canReload,
  reload,
  onMissing,
}: {
  scene: Scene | null;
  ready: boolean;
  targetRef: RefObject<T | null>;
  canReload: () => boolean;
  reload: (target: T) => Promise<SceneReloadResult>;
  onMissing: () => void;
}) {
  const handlers = useRef({ canReload, reload, onMissing });
  useEffect(() => {
    handlers.current = { canReload, reload, onMissing };
  });
  useEffect(() => {
    const active = targetRef.current;
    if (!scene || !ready || !active || !handlers.current.canReload()) return;
    let cancelled = false;
    void handlers.current
      .reload(active)
      .then((result) => {
        if (!cancelled && result === "missing") handlers.current.onMissing();
      })
      .catch(showToolError);
    return () => {
      cancelled = true;
    };
  }, [scene, ready, targetRef]);
}
