import { useEffect, useState } from "react";
import type { ObjectInfoResult, ObjectInfoSelection, PlaterSession, Scene } from "@ares-slicer/wasm";
import { fixModel, type FixModelTarget } from "../state/fixModel";
import { useApp } from "../state/store";

/**
 * NotificationManager::bbl_show_objectsinfo_notification (`NotificationManager.cpp:3436-3470`,
 * `Plater.cpp:23757-23852`): object info line with clickable " (Repair)" when open edges remain.
 */
export function ObjectInfoNotice() {
  const scene = useApp((state) => state.scene);
  const plater = useApp((state) => state.plater);
  const selectedObject = useApp((state) => state.selectedObject);
  const selectedInstance = useApp((state) => state.selectedInstance);
  const selection = useApp((state) => state.filamentSelection);
  const loadObject = useApp((state) => state.objectInfoLoad);
  if (!scene || !plater) return null;
  const objectIndex = (id: number) => scene.objects.findIndex(({ id: candidate }) => candidate === id);
  const volumeIndex = (object: number, id: number) =>
    scene.objects[object]?.volumes.findIndex(({ id: candidate }) => candidate === id) ?? -1;
  let infoSelection: ObjectInfoSelection;
  let repair: FixModelTarget | null = null;
  if (selection.length > 1) {
    infoSelection = selection.every((item) => item.volume !== undefined)
      ? { kind: "multipleParts", count: selection.length }
      : { kind: "multipleObjects", count: selection.length };
  } else if (selection.length === 1) {
    const target = selection[0];
    const object = objectIndex(target.object);
    if (object < 0) return null;
    if (target.volume !== undefined) {
      const volume = volumeIndex(object, target.volume);
      if (volume < 0) return null;
      const instance = target.instance ?? selectedInstance ?? 0;
      infoSelection = { kind: "part", object, instance, volume };
      repair = { kind: "volumes", object, volumes: [volume] };
    } else if (target.instance !== undefined || selectedInstance !== null) {
      const instance = target.instance ?? selectedInstance ?? 0;
      infoSelection = { kind: "instance", object, instance };
      repair = { kind: "objects", objects: [object] };
    } else {
      infoSelection = { kind: "object", object };
      repair = { kind: "objects", objects: [object] };
    }
  } else if (selectedObject !== null) {
    const object = objectIndex(selectedObject);
    if (object < 0) return null;
    infoSelection =
      selectedInstance === null ? { kind: "object", object } : { kind: "instance", object, instance: selectedInstance };
    repair = { kind: "objects", objects: [object] };
  } else if (loadObject !== null) {
    const object = objectIndex(loadObject);
    if (object < 0) return null;
    infoSelection = { kind: "object", object };
    repair = { kind: "objects", objects: [object] };
  } else {
    return null;
  }
  const key = JSON.stringify(infoSelection);
  return <ObjectInfoLoader key={key} plater={plater} scene={scene} selection={infoSelection} repair={repair} />;
}

function ObjectInfoLoader({
  plater,
  scene,
  selection,
  repair,
}: {
  plater: PlaterSession;
  scene: Scene;
  selection: ObjectInfoSelection;
  repair: FixModelTarget | null;
}) {
  const [result, setResult] = useState<ObjectInfoResult | null>(null);
  useEffect(() => {
    if (!scene) return;
    let stale = false;
    void plater
      .objectInfo(selection)
      .then((answer) => {
        if (!stale) setResult(answer);
      })
      .catch(() => {
        if (!stale) setResult(null);
      });
    return () => {
      stale = true;
    };
  }, [plater, scene, selection]);
  if (!result || !result.text) return null;
  return (
    <div
      className={`notification${result.warning ? " warning" : ""}`}
      role={result.warning ? "alert" : "status"}
      data-testid="object-info-notice"
      data-warning={result.warning}
    >
      <p>{result.text}</p>
      {result.warning && repair && (
        <button
          type="button"
          className="notification-link"
          data-testid="object-info-repair"
          onClick={() => void fixModel(repair)}
        >
          {" (Repair)"}
        </button>
      )}
    </div>
  );
}
