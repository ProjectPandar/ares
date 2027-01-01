import { useEffect, useState } from "react";
import { useRouterState } from "@tanstack/react-router";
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
  const selection = useApp((state) => state.filamentSelection);
  const loadObject = useApp((state) => state.objectInfoLoad);
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  if (!scene || !plater || pathname === "/preview") return null;
  const objectIndex = (id: number) => scene.objects.findIndex(({ id: candidate }) => candidate === id);
  const volumeIndex = (object: number, id: number) =>
    scene.objects[object]?.volumes.findIndex(({ id: candidate }) => candidate === id) ?? -1;
  const items: ObjectInfoSelection[] = [];
  if (selection.length > 0) {
    for (const target of selection) {
      const object = objectIndex(target.object);
      if (object < 0) return null;
      const item: ObjectInfoSelection = { object };
      if (target.instance !== undefined) item.instance = target.instance;
      if (target.volume !== undefined) {
        const volume = volumeIndex(object, target.volume);
        if (volume < 0) return null;
        item.volume = volume;
      }
      items.push(item);
    }
  } else if (loadObject !== null) {
    const object = objectIndex(loadObject);
    if (object < 0) return null;
    items.push({ object });
  } else {
    return null;
  }
  const key = JSON.stringify(items);
  return <ObjectInfoLoader key={key} plater={plater} scene={scene} selection={items} />;
}

function ObjectInfoLoader({
  plater,
  scene,
  selection,
}: {
  plater: PlaterSession;
  scene: Scene;
  selection: ObjectInfoSelection[];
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
  const repair: FixModelTarget | null =
    result.warning && result.repair
      ? result.repair.volume === null
        ? { kind: "objects", objects: [result.repair.object] }
        : { kind: "volumes", object: result.repair.object, volumes: [result.repair.volume] }
      : null;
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
