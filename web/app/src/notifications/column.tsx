import type { ObjectInfoResult, ObjectInfoSelection, Scene } from "@ares-slicer/wasm";
import { useRouterState } from "@tanstack/react-router";
import { useEffect, useMemo, useRef, useState } from "react";
import { queueObjectInfoRepair, type FixModelTarget } from "../state/fixModel";
import { openSimplify } from "../state/simplify";
import { simplifyNoticeObjects } from "../state/simplifyNotices";
import { useApp } from "../state/store";
import { type NotificationInput, notifications } from "./center";

function useToolErrorNotice() {
  const error = useApp((state) => state.toolError);
  useEffect(() => {
    notifications.syncSource(
      "tool-error",
      error
        ? [
            {
              type: "tool-error",
              key: "tool-error",
              level: "error",
              text: error,
              role: "alert",
              testId: "tool-error-notice",
              closable: true,
              onClose: () => useApp.setState({ toolError: undefined }),
            },
          ]
        : [],
    );
  }, [error]);
}

function objectInfoItems(
  scene: Scene,
  selection: readonly { object: number; instance?: number; volume?: number }[],
  loadObject: number | null,
): ObjectInfoSelection[] | null {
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
  } else return null;
  return items;
}

function useObjectInfoNotice() {
  const scene = useApp((state) => state.scene);
  const plater = useApp((state) => state.plater);
  const selection = useApp((state) => state.filamentSelection);
  const loadObject = useApp((state) => state.objectInfoLoad);
  const useInches = useApp((state) => state.useInches);
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const activeGizmo = useApp((state) => state.activeGizmo);
  const items = useMemo(
    () => (scene ? objectInfoItems(scene, selection, loadObject) : null),
    [scene, selection, loadObject],
  );
  const key = items ? `${JSON.stringify(items)}|${useInches}` : "";
  const [loaded, setLoaded] = useState<{ key: string; result: ObjectInfoResult | null }>({ key: "", result: null });
  useEffect(() => {
    if (!plater || !items) return;
    let stale = false;
    void plater.objectInfo(items, useInches).then(
      (result) => {
        if (!stale) setLoaded({ key, result });
      },
      () => {
        if (!stale) setLoaded({ key, result: null });
      },
    );
    return () => {
      stale = true;
    };
  }, [plater, key, items, useInches]);
  const result = loaded.key === key ? loaded.result : null;
  useEffect(() => {
    if (!result?.text) {
      notifications.syncSource("object-info", []);
      return;
    }
    const repair: FixModelTarget | null =
      result.warning && result.repair
        ? result.repair.volume === null
          ? { kind: "objects", objects: [result.repair.object] }
          : { kind: "volumes", object: result.repair.object, volumes: [result.repair.volume] }
        : null;
    notifications.syncSource("object-info", [
      {
        type: "object-info",
        key: "object-info",
        level: "print-info",
        durationMs: 864_000_000,
        text: result.text,
        role: "status",
        testId: "object-info-notice",
        closable: true,
        hidden: pathname !== "/prepare" || activeGizmo === "assemble",
        attrs: { "data-warning": String(result.warning) },
        link:
          result.warning && repair
            ? { label: " (Repair)", testId: "object-info-repair", onClick: () => queueObjectInfoRepair(repair) }
            : undefined,
      },
    ]);
  }, [result, pathname, activeGizmo]);
}

function useFixModelNotices() {
  const cgal = useApp((state) => state.cgalFinishedNotice);
  const painting = useApp((state) => state.paintingRemovedNotice);
  const conflict = useApp((state) => state.toolbarConflictNotice);
  useEffect(() => {
    const inputs: NotificationInput[] = [];
    if (painting || conflict)
      inputs.push({
        type: "painting-removed",
        key: "painting-removed",
        level: "print-info",
        durationMs: 10_000,
        text: (conflict ?? painting)!,
        role: "status",
        testId: conflict ? "toolbar-conflict-notice" : "painting-removed-notice",
        closable: true,
        onClose: () => useApp.setState({ paintingRemovedNotice: null, toolbarConflictNotice: null }),
      });
    if (cgal)
      inputs.push({
        type: "cgal-finished",
        key: "cgal-finished",
        level: "print-info-short",
        durationMs: 5_000,
        text: cgal,
        role: "status",
        testId: "fix-model-notice",
        closable: true,
        onClose: () => useApp.setState({ cgalFinishedNotice: null }),
      });
    notifications.syncSource("fix-model", inputs);
  }, [cgal, painting, conflict]);
}

function useSimplifyNotices() {
  const scene = useApp((state) => state.scene);
  const dismissed = useApp((state) => state.dismissedSimplifyNotices);
  const message = useApp((state) => state.simplifyMessage);
  const notice = useApp((state) => state.simplifyNotice);
  const objects = useMemo(
    () => simplifyNoticeObjects(scene).filter(({ id }) => !dismissed.includes(id)),
    [scene, dismissed],
  );
  useEffect(() => {
    const inputs: NotificationInput[] = [];
    if (message)
      inputs.push({
        type: "simplify-message",
        key: "message",
        level: "warning",
        text: message,
        role: "alert",
        closable: true,
        onClose: () => useApp.setState({ simplifyMessage: null }),
      });
    if (notice)
      inputs.push({
        type: "simplify-painting-notice",
        key: "painting",
        level: "regular",
        text: notice.text,
        role: "status",
        testId: "simplify-painting-notice",
        closable: true,
        onClose: () => useApp.setState({ simplifyNotice: null }),
      });
    for (const object of objects) {
      inputs.push({
        type: "simplify-suggestion",
        key: `simplify-${object.id}`,
        level: "print-info",
        durationMs: 0,
        stack: true,
        text: `Processing model '${object.name}' with more than 1M triangles could be slow. It is highly recommended to simplify the model.`,
        role: "status",
        testId: "simplify-notice",
        closable: true,
        link: { label: "Simplify model", onClick: () => openSimplify(object.id, object.volumeId) },
        onClose: () =>
          useApp.setState((state) => ({
            dismissedSimplifyNotices: [...new Set([...state.dismissedSimplifyNotices, object.id])],
          })),
      });
    }
    notifications.syncSource("simplify", inputs);
  }, [message, notice, objects]);
}

function useUpdatedItemsNotice() {
  const scene = useApp((state) => state.scene);
  const plater = useApp((state) => state.plater);
  const seen = useRef<{ plater: unknown; ids: Set<number> }>({ plater: null, ids: new Set() });
  const visible = useRef<{ id: string | null; count: number }>({ id: null, count: 0 });
  useEffect(() => {
    if (seen.current.plater !== plater) {
      seen.current = { plater, ids: new Set() };
      visible.current = { id: null, count: 0 };
    }
    if (!scene) {
      seen.current.ids.clear();
      return;
    }
    const added = scene.objects.filter(
      (object) =>
        !seen.current.ids.has(object.id) &&
        object.isCut === true &&
        object.hasCutConnectors === true &&
        object.volumes.length > 1,
    );
    for (const object of scene.objects) seen.current.ids.add(object.id);
    if (added.length === 0) return;
    const stillVisible =
      visible.current.id !== null &&
      notifications
        .getSnapshot()
        .some((notice) => notice.id === visible.current.id && notice.type === "updated-items-info");
    const count = (stillVisible ? visible.current.count : 0) + added.length;
    const text =
      count === 1
        ? "1 object was loaded as a part of cut object."
        : `${count} objects were loaded as parts of cut object.`;
    const id = notifications.publish({
      type: "updated-items-info",
      level: "print-info",
      text,
      role: "status",
      testId: "updated-items-notice",
      durationMs: 10_000,
      closable: true,
    });
    visible.current = { id, count };
  }, [scene, plater]);
}

function useExportNotice() {
  const notices = useApp((state) => state.exportNotices);
  useEffect(() => {
    notifications.syncSource(
      "export-notice",
      notices?.length
        ? [
            {
              type: "export-notice",
              key: "export",
              level: "warning",
              text: notices.join("\n"),
              role: "alert",
              testId: "export-notice",
              closable: true,
              onClose: () => useApp.setState({ exportNotices: undefined }),
            },
          ]
        : [],
    );
  }, [notices]);
}

function usePresetLoadNotice() {
  const notice = useApp((state) => state.presetLoadNotice);
  useEffect(() => {
    notifications.syncSource(
      "preset-load-notice",
      notice
        ? [
            {
              type: "preset-load-notice",
              key: "preset-load",
              level: "error",
              text: notice,
              role: "alert",
              testId: "preset-load-notice",
              closable: false,
            },
          ]
        : [],
    );
  }, [notice]);
}

export function useColumnNotices() {
  useToolErrorNotice();
  useObjectInfoNotice();
  useFixModelNotices();
  useSimplifyNotices();
  useUpdatedItemsNotice();
  useExportNotice();
  usePresetLoadNotice();
}
