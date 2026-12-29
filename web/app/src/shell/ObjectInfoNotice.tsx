import { useEffect, useState } from "react";
import type { ObjectInfoResult, PlaterSession, Scene } from "@ares-slicer/wasm";
import { fixModel, type FixModelTarget } from "../state/fixModel";
import { useApp } from "../state/store";

/**
 * NotificationManager::bbl_show_objectsinfo_notification (`NotificationManager.cpp:3436-3470`,
 * `Plater.cpp:23756-23855`): object info line with clickable " (Repair)" when open edges remain.
 */
export function ObjectInfoNotice() {
  const scene = useApp((state) => state.scene);
  const plater = useApp((state) => state.plater);
  const selectedObject = useApp((state) => state.selectedObject);
  const selectedInstance = useApp((state) => state.selectedInstance);
  const selection = useApp((state) => state.filamentSelection);
  let object = selectedObject === null ? -1 : (scene?.objects.findIndex(({ id }) => id === selectedObject) ?? -1);
  const instance = selectedInstance ?? 0;
  let volume: number | undefined;
  let target: FixModelTarget | null = null;
  if (object >= 0 && scene) {
    const singleVolume = selection.length === 1 ? selection[0] : null;
    if (
      singleVolume &&
      singleVolume.object === selectedObject &&
      singleVolume.volume !== undefined &&
      (singleVolume.instance === undefined || singleVolume.instance === (selectedInstance ?? undefined))
    ) {
      volume = scene.objects[object].volumes.findIndex(({ id }) => id === singleVolume.volume);
      if (volume < 0) volume = undefined;
      else target = { kind: "volumes", object, volumes: [volume] };
    }
    if (!target) target = { kind: "objects", objects: [object] };
  } else if (scene && selectedObject === null) {
    // Native selects loaded geometry and shows its info; pick the first damaged object on load.
    object = scene.objects.findIndex(({ warning }) => warning);
    if (object >= 0) target = { kind: "objects", objects: [object] };
  }
  if (!plater || !scene || object < 0 || !target) return null;
  return (
    <ObjectInfoLoader
      key={`${object}-${instance}-${volume ?? "-"}`}
      plater={plater}
      scene={scene}
      object={object}
      instance={instance}
      volume={volume}
      target={target}
    />
  );
}

function ObjectInfoLoader({
  plater,
  scene,
  object,
  instance,
  volume,
  target,
}: {
  plater: PlaterSession;
  scene: Scene;
  object: number;
  instance: number;
  volume?: number;
  target: FixModelTarget;
}) {
  const [result, setResult] = useState<ObjectInfoResult | null>(null);
  useEffect(() => {
    if (!scene) return;
    let stale = false;
    void plater
      .objectInfo(object, instance, volume)
      .then((answer) => {
        if (!stale) setResult(answer);
      })
      .catch(() => {
        if (!stale) setResult(null);
      });
    return () => {
      stale = true;
    };
  }, [plater, scene, object, instance, volume]);
  if (!result) return null;
  return (
    <div
      className={`notification${result.warning ? " warning" : ""}`}
      role={result.warning ? "alert" : "status"}
      data-testid="object-info-notice"
      data-warning={result.warning}
    >
      <p>{result.text}</p>
      {result.warning && (
        <button
          type="button"
          className="notification-link"
          data-testid="object-info-repair"
          onClick={() => void fixModel(target)}
        >
          {" (Repair)"}
        </button>
      )}
    </div>
  );
}
