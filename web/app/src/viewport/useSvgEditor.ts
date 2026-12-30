import type { SvgMirrorAxis, SvgVolumeSettings, SvgVolumeType } from "@ares-slicer/wasm";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  bakeSvgVolume,
  changeSvgFile,
  changeSvgOperation,
  forgetSvgPath,
  mirrorSvgVolume,
  saveSvgAs,
  svgFileName,
  updateSvgVolume,
  type SvgTarget,
} from "../state/svgText";
import { setSvgController } from "../state/svgController";
import { useApp } from "../state/store";
import { OPERATIONS, findInitialTarget, messageOf, type Operation } from "./embossEditorHelpers";

interface Numeric {
  depth: number;
  width: number;
  height: number;
  scaleX: number;
  scaleY: number;
}

function snapshot(settings: SvgVolumeSettings): string {
  const values: Numeric = {
    depth: settings.depth,
    width: settings.width,
    height: settings.height,
    scaleX: settings.scaleX,
    scaleY: settings.scaleY,
  };
  return JSON.stringify(values);
}

function ratioValid(ratio: number) {
  return Number.isFinite(ratio) && Math.abs(ratio - 1) >= 1e-5 && ratio <= 1e4 && ratio >= 1e-4;
}

/** State and edits of the open SVG window, serialized behind one pending update. */
export function useSvgEditor(onClose: () => void) {
  const plater = useApp((state) => state.plater);
  const scene = useApp((state) => state.scene);
  const selectedObject = useApp((state) => state.selectedObject);
  const selection = useApp((state) => state.filamentSelection);
  const mode = useApp((state) => state.mode);

  const initial = useMemo(
    () => findInitialTarget(plater, scene, selectedObject, selection),
    [plater, scene, selectedObject, selection],
  );

  const [settings, setSettings] = useState<SvgVolumeSettings | null>(null);
  const [target, setTarget] = useState<SvgTarget | null>(initial);
  const [fileText, setFileText] = useState("");
  const [fileBytes, setFileBytes] = useState<Uint8Array>(new Uint8Array());
  const [ready, setReady] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [changingType, setChangingType] = useState(false);
  const [pendingType, setPendingType] = useState<Operation | null>(null);
  const [keepRatio, setKeepRatio] = useState(true);

  const started = useRef(false);
  const platerRef = useRef(plater);
  useEffect(() => {
    platerRef.current = plater;
  }, [plater]);
  const settingsRef = useRef<SvgVolumeSettings | null>(null);
  const targetRef = useRef<SvgTarget | null>(initial);
  const appliedRef = useRef("");
  const timerRef = useRef<number | undefined>(undefined);
  const runningRef = useRef(false);
  const runningPromiseRef = useRef<Promise<void>>(Promise.resolve());
  const flushRef = useRef<() => Promise<void>>(async () => {});

  const putSettings = useCallback((next: SvgVolumeSettings | null) => {
    settingsRef.current = next;
    setSettings(next);
  }, []);
  const putTarget = useCallback((next: SvgTarget | null) => {
    targetRef.current = next;
    setTarget(next);
  }, []);

  const loadStored = useCallback(
    async (active: SvgTarget, syncFile: boolean) => {
      if (!plater) return null;
      const stored = await plater.svgVolumeSettings(active.object, active.volume);
      if (!stored) return null;
      if (syncFile) {
        const bytes = await plater.svgVolumeFile(active.object, active.volume);
        setFileBytes(bytes);
        setFileText(new TextDecoder().decode(bytes));
      }
      putSettings(stored);
      appliedRef.current = snapshot(stored);
      return stored;
    },
    [plater, putSettings],
  );

  const drain = useCallback(async function drain(): Promise<void> {
    if (runningRef.current) {
      await runningPromiseRef.current;
      return drain();
    }
    runningRef.current = true;
    runningPromiseRef.current = (async () => {
      try {
        for (;;) {
          const activeTarget = targetRef.current;
          const next = settingsRef.current;
          if (!activeTarget || !next) return;
          const applied = appliedRef.current ? (JSON.parse(appliedRef.current) as Numeric) : null;
          const update = {
            depth: next.depth,
            width: applied === null || next.width !== applied.width ? next.width : null,
            height: applied === null || next.height !== applied.height ? next.height : null,
          };
          if (applied !== null && update.width === null && update.height === null && next.depth === applied.depth)
            return;
          if (!(await updateSvgVolume(activeTarget, update))) return;
          const fresh = await platerRef.current?.svgVolumeSettings(activeTarget.object, activeTarget.volume);
          if (!fresh) return;
          appliedRef.current = snapshot(fresh);
          if (snapshot(settingsRef.current!) === snapshot(next)) {
            settingsRef.current = fresh;
            setSettings(fresh);
          }
          if (snapshot(settingsRef.current!) === appliedRef.current) return;
        }
      } finally {
        runningRef.current = false;
      }
    })();
    await runningPromiseRef.current;
  }, []);

  const flush = useCallback(async () => {
    window.clearTimeout(timerRef.current);
    await drain();
  }, [drain]);
  useEffect(() => {
    flushRef.current = flush;
  }, [flush]);

  useEffect(() => {
    if (started.current || !plater || !scene) return;
    started.current = true;
    void (async () => {
      try {
        const start = targetRef.current;
        if (!start) throw new Error("Select an SVG volume to edit.");
        const stored = await loadStored(start, true);
        if (!stored) throw new Error("Select an SVG volume to edit.");
        setReady(true);
      } catch (failure) {
        setError(messageOf(failure));
        setReady(true);
      }
    })();
  }, [plater, scene, loadStored]);

  useEffect(() => {
    if (!ready || !settings) return;
    if (snapshot(settings) === appliedRef.current) return;
    window.clearTimeout(timerRef.current);
    timerRef.current = window.setTimeout(() => {
      void drain()
        .then(() => setError(null))
        .catch((failure: unknown) => setError(messageOf(failure)));
    }, 80);
    return () => window.clearTimeout(timerRef.current);
  }, [ready, settings, drain]);

  // Undo/redo reloads the model snapshot: refresh the window fields when no local edit is pending.
  useEffect(() => {
    const active = targetRef.current;
    if (!scene || !ready || !active || runningRef.current || !settingsRef.current) return;
    if (snapshot(settingsRef.current) !== appliedRef.current) return;
    let cancelled = false;
    void plater
      ?.svgVolumeSettings(active.object, active.volume)
      .then((fresh) => {
        if (cancelled || !fresh || runningRef.current) return;
        if (snapshot(settingsRef.current!) !== appliedRef.current) return;
        putSettings(fresh);
        appliedRef.current = snapshot(fresh);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [scene, ready, plater, putSettings]);

  useEffect(() => {
    const active = target;
    if (!ready || !active) return;
    setSvgController({
      volumeId: active.volumeId,
      objectId: active.objectId,
      flush: () => flushRef.current(),
      pick: async (hit) => {
        const state = useApp.getState();
        if (!state.plater || !targetRef.current) return "close";
        if (hit) {
          if (hit.volumeId === targetRef.current.volumeId) return "keep";
          const object = state.scene?.objects.findIndex(({ id }) => id === hit.objectId) ?? -1;
          const volume =
            object >= 0 ? state.scene!.objects[object].volumes.findIndex(({ id }) => id === hit.volumeId) : -1;
          if (volume >= 0 && (await state.plater.svgVolumeSettings(object, volume))) return "select";
        }
        await flushRef.current();
        return "close";
      },
    });
    return () => {
      setSvgController(null);
      window.clearTimeout(timerRef.current);
    };
  }, [ready, target]);

  const apply = (change: Partial<SvgVolumeSettings>) => {
    const base = settingsRef.current;
    if (!base) return;
    putSettings({ ...base, ...change });
  };

  const commit = () => {
    void flushRef.current().catch((failure: unknown) => setError(messageOf(failure)));
  };

  const setDepth = (value: number | null) => {
    if (value === null) return;
    apply({ depth: value });
    commit();
  };

  const setSize = (width: number | null, height: number | null) => {
    const base = settingsRef.current;
    if (!base) return;
    let nextWidth = base.width;
    let nextHeight = base.height;
    let scaleX = base.scaleX;
    let scaleY = base.scaleY;
    if (width !== null && base.width > 0 && ratioValid(width / base.width)) {
      scaleX *= width / base.width;
      nextWidth = width;
    }
    if (height !== null && base.height > 0 && ratioValid(height / base.height)) {
      scaleY *= height / base.height;
      nextHeight = height;
    }
    putSettings({ ...base, width: nextWidth, height: nextHeight, scaleX, scaleY });
    commit();
  };

  const setLockedWidth = (width: number) => {
    const base = settingsRef.current;
    if (!base || base.width <= 0) return;
    const ratio = width / base.width;
    if (!ratioValid(ratio)) return;
    setSize(width, base.height * ratio);
  };

  const resetScale = () => {
    const base = settingsRef.current;
    if (!base) return;
    setSize(base.width / base.scaleX, base.height / base.scaleY);
  };

  const changeFile = async (file: File) => {
    if (!targetRef.current) return;
    try {
      await flush();
      if (!(await changeSvgFile(targetRef.current, file))) return;
      const stored = await loadStored(targetRef.current, true);
      if (stored) setError(null);
    } catch (failure) {
      setError(messageOf(failure));
    }
  };

  const forgetPath = async () => {
    if (!targetRef.current) return;
    try {
      await flush();
      await forgetSvgPath(targetRef.current);
      await loadStored(targetRef.current, false);
      setError(null);
    } catch (failure) {
      setError(messageOf(failure));
    }
  };

  const saveAs = async () => {
    const base = settingsRef.current;
    if (!base || !targetRef.current) return;
    const name = `${svgFileName(base.path, base.pathIn3mf)}.svg`;
    const url = URL.createObjectURL(
      new Blob(
        [fileBytes.buffer.slice(fileBytes.byteOffset, fileBytes.byteOffset + fileBytes.byteLength) as ArrayBuffer],
        {
          type: "image/svg+xml",
        },
      ),
    );
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = name;
    anchor.click();
    URL.revokeObjectURL(url);
    try {
      await flush();
      await saveSvgAs(targetRef.current, name);
      await loadStored(targetRef.current, false);
      setError(null);
    } catch (failure) {
      setError(messageOf(failure));
    }
  };

  const bake = async () => {
    if (!targetRef.current) return;
    try {
      await flush();
      if (await bakeSvgVolume(targetRef.current)) onClose();
    } catch (failure) {
      setError(messageOf(failure));
    }
  };

  const mirror = async (axis: SvgMirrorAxis) => {
    if (!targetRef.current) return;
    try {
      await flush();
      await mirrorSvgVolume(targetRef.current, axis);
      await loadStored(targetRef.current, false);
      setError(null);
    } catch (failure) {
      setError(messageOf(failure));
    }
  };

  const changeType = async (nextType: Operation) => {
    if (!target || !settings || changingType) return;
    await flushRef.current();
    setPendingType(nextType);
    setChangingType(true);
    try {
      const next = await changeSvgOperation(target, nextType as SvgVolumeType);
      if (next) putTarget(next);
      await loadStored(next ?? target, false);
      setError(null);
    } catch (failure) {
      setError(messageOf(failure));
    } finally {
      setPendingType(null);
      setChangingType(false);
    }
  };

  const sceneType: Operation =
    target && scene?.objects[target.object]?.volumes[target.volume]?.type
      ? (scene.objects[target.object].volumes[target.volume].type as Operation)
      : "ModelPart";
  const currentType = pendingType ?? sceneType;
  const modelParts =
    target && scene?.objects[target.object]
      ? scene.objects[target.object].volumes.filter(({ type }) => type === "ModelPart").length
      : 0;
  const onlyPart = sceneType === "ModelPart" && modelParts <= 1;
  const operations = mode === "simple" ? OPERATIONS.slice(0, 2) : OPERATIONS;
  const canReset = settings ? Math.abs(settings.scaleX - 1) > 1e-6 || Math.abs(settings.scaleY - 1) > 1e-6 : false;

  return {
    settings,
    target,
    fileText,
    ready,
    error,
    changingType,
    keepRatio,
    currentType,
    onlyPart,
    operations,
    canReset,
    fileName: settings ? svgFileName(settings.path, settings.pathIn3mf) : "",
    setKeepRatio,
    setDepth,
    setSize,
    setLockedWidth,
    resetScale,
    changeFile,
    forgetPath,
    saveAs,
    bake,
    mirror,
    changeType,
    flush,
  };
}
