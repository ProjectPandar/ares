import type { TextFontMetadata, TextFontProp, TextVolumeSettings } from "@ares-slicer/wasm";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  changeEmbossOperation,
  defaultEmbossSettings,
  deleteEmptyEmbossVolume,
  isEmbossTextEmpty,
  resolveEmbossTarget,
  setEmbossFromSurface,
  updateEmbossVolume,
  withFontStyle,
  type EmbossTarget,
} from "../state/embossText";
import {
  DEFAULT_EMBOSS_FONT,
  addUserEmbossFont,
  ensureEmbossFont,
  listEmbossFonts,
  missingGlyphs,
  type EmbossFontEntry,
  type ResolvedEmbossFont,
} from "../state/embossFonts";
import { setEmbossController } from "../state/embossController";
import { useApp } from "../state/store";
import { showToolError } from "../state/toolError";
import { OPERATIONS, findInitialTarget, messageOf, type Operation } from "./embossEditorHelpers";
import { useEmbossSceneReload, type SceneReloadResult } from "./useEmbossSceneReload";

/** State and edits of the open Emboss window, serialized behind one pending update. */
export function useEmbossEditor(onClose: () => void) {
  const plater = useApp((state) => state.plater);
  const scene = useApp((state) => state.scene);
  const selectedObject = useApp((state) => state.selectedObject);
  const selection = useApp((state) => state.filamentSelection);
  const mode = useApp((state) => state.mode);

  const initial = useMemo(
    () => findInitialTarget(plater, scene, selectedObject, selection),
    [plater, scene, selectedObject, selection],
  );

  const [fonts, setFonts] = useState<EmbossFontEntry[]>([]);
  const [settings, setSettings] = useState<TextVolumeSettings | null>(null);
  const [target, setTarget] = useState<EmbossTarget | null>(initial);
  const [metadata, setMetadata] = useState<TextFontMetadata | null>(null);
  const [unknownMissing, setUnknownMissing] = useState<string | null>(null);
  const [pendingPath, setPendingPath] = useState("");
  const [missingChars, setMissingChars] = useState("");
  const [ready, setReady] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [changingType, setChangingType] = useState(false);
  const [pendingType, setPendingType] = useState<Operation | null>(null);

  const started = useRef(false);
  const settingsRef = useRef<TextVolumeSettings | null>(null);
  const targetRef = useRef<EmbossTarget | null>(initial);
  const unknownRef = useRef<string | null>(null);
  const appliedRef = useRef("");
  const timerRef = useRef<number | undefined>(undefined);
  const runningRef = useRef(false);
  const runningPromiseRef = useRef<Promise<void>>(Promise.resolve());
  const flushRef = useRef<() => Promise<void>>(async () => {});
  const pendingRef = useRef<ResolvedEmbossFont | null>(null);
  const metadataRef = useRef<TextFontMetadata | null>(null);

  const putSettings = useCallback((next: TextVolumeSettings) => {
    settingsRef.current = next;
    setSettings(next);
  }, []);
  const putMetadata = useCallback((next: TextFontMetadata | null) => {
    metadataRef.current = next;
    setMetadata(next);
  }, []);
  const putTarget = useCallback((next: EmbossTarget | null) => {
    targetRef.current = next;
    setTarget(next);
  }, []);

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
          if (!activeTarget || !next || unknownRef.current || isEmbossTextEmpty(next.text)) return;
          const serialized = JSON.stringify(next);
          if (serialized === appliedRef.current) return;
          if (!(await updateEmbossVolume(activeTarget, next))) return;
          appliedRef.current = serialized;
          if (JSON.stringify(settingsRef.current) === serialized) return;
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

  const applyStored = useCallback(
    async (stored: TextVolumeSettings) => {
      if (!plater) return;
      const resolved = await ensureEmbossFont(plater, stored.style);
      if (resolved) {
        const normalized = withFontStyle(stored, resolved);
        putSettings(normalized);
        appliedRef.current = JSON.stringify(normalized);
        putMetadata(resolved.metadata);
        pendingRef.current = resolved;
        setPendingPath(resolved.path);
        unknownRef.current = null;
        setUnknownMissing(null);
      } else {
        const missing = stored.style.path || stored.style.prop.faceName || "";
        putSettings(stored);
        appliedRef.current = JSON.stringify(stored);
        unknownRef.current = missing;
        setUnknownMissing(missing);
        const similar = await ensureEmbossFont(plater, defaultEmbossSettings().style);
        if (similar) {
          pendingRef.current = similar;
          setPendingPath(similar.path);
          putMetadata(similar.metadata);
        }
      }
    },
    [plater, putSettings, putMetadata],
  );

  useEffect(() => {
    if (started.current || !plater || !scene) return;
    started.current = true;
    void (async () => {
      try {
        setFonts(await listEmbossFonts());
        const start = targetRef.current;
        if (!start) throw new Error("Select a text volume to edit.");
        const indices = resolveEmbossTarget(start);
        if (!indices) throw new Error("Select a text volume to edit.");
        const stored = await plater.textVolumeSettings(indices.object, indices.volume);
        if (!stored) throw new Error("Select a text volume to edit.");
        await applyStored(stored);
        setReady(true);
      } catch (failure) {
        setError(messageOf(failure));
        setReady(true);
      }
    })();
  }, [plater, scene, applyStored]);

  useEffect(() => {
    if (!ready || !settings || unknownMissing) return;
    if (isEmbossTextEmpty(settings.text)) return;
    const serialized = JSON.stringify(settings);
    if (serialized === appliedRef.current) return;
    window.clearTimeout(timerRef.current);
    timerRef.current = window.setTimeout(() => {
      void drain()
        .then(() => setError(null))
        .catch((failure: unknown) => setError(messageOf(failure)));
    }, 180);
    return () => window.clearTimeout(timerRef.current);
  }, [ready, settings, unknownMissing, drain]);

  const canReload = () =>
    !runningRef.current && targetRef.current !== null && JSON.stringify(settingsRef.current) === appliedRef.current;

  const reloadFromScene = async (active: EmbossTarget): Promise<SceneReloadResult> => {
    if (!plater || !canReload()) return "skipped";
    const indices = resolveEmbossTarget(active);
    if (!indices) return "missing";
    const stored = await plater.textVolumeSettings(indices.object, indices.volume);
    if (!stored) return "missing";
    if (!canReload()) return "skipped";
    await applyStored(stored);
    setError(null);
    return "loaded";
  };

  useEmbossSceneReload({
    scene,
    ready,
    targetRef,
    canReload,
    reload: reloadFromScene,
    onMissing: () => {
      putTarget(null);
      onClose();
    },
  });

  useEffect(() => {
    const active = target;
    if (!ready || !active) return;
    setEmbossController({
      volumeId: active.volumeId,
      objectId: active.objectId,
      getSettings: () => settingsRef.current,
      flush: async () => {
        try {
          await flushRef.current();
        } catch (failure) {
          showToolError(failure);
        }
      },
      pick: async (hit) => {
        const state = useApp.getState();
        const current = settingsRef.current;
        if (!state.plater || !targetRef.current) return "close";
        if (hit) {
          if (hit.volumeId === targetRef.current.volumeId) return "keep";
          const object = state.scene?.objects.findIndex(({ id }) => id === hit.objectId) ?? -1;
          const volume =
            object >= 0 ? state.scene!.objects[object].volumes.findIndex(({ id }) => id === hit.volumeId) : -1;
          if (volume >= 0 && (await state.plater.textVolumeSettings(object, volume))) return "select";
        }
        if (current && isEmbossTextEmpty(current.text)) await deleteEmptyEmbossVolume(targetRef.current, current.text);
        else await flushRef.current();
        return "close";
      },
    });
    return () => {
      setEmbossController(null);
      window.clearTimeout(timerRef.current);
    };
  }, [ready, target]);

  useEffect(() => {
    if (!plater || !settings || unknownMissing) return;
    let cancelled = false;
    const collection = settings.style.prop.collectionNumber ?? 0;
    void missingGlyphs(plater, settings.style.path, collection, settings.text).then((missing) => {
      if (!cancelled) setMissingChars(missing);
    });
    return () => {
      cancelled = true;
    };
  }, [plater, settings, unknownMissing]);

  const applyFont = (resolved: ResolvedEmbossFont, base = settingsRef.current) => {
    if (!base) return;
    putSettings(withFontStyle(base, resolved));
    putMetadata(resolved.metadata);
    pendingRef.current = resolved;
    setPendingPath(resolved.path);
    setError(null);
  };

  const resolvePath = async (path: string) => {
    if (!plater || !settingsRef.current) return null;
    return ensureEmbossFont(plater, { ...settingsRef.current.style, path });
  };

  const selectFont = async (path: string) => {
    const resolved = await resolvePath(path);
    if (!resolved) {
      setError(`UnknownFont: ${path}`);
      return;
    }
    if (unknownMissing) {
      pendingRef.current = resolved;
      setPendingPath(resolved.path);
      putMetadata(resolved.metadata);
    } else {
      applyFont(resolved);
    }
  };

  const addFont = async (file: File) => {
    if (!plater) return;
    try {
      const resolved = await addUserEmbossFont(plater, file);
      setFonts(await listEmbossFonts());
      if (unknownMissing) {
        pendingRef.current = resolved;
        setPendingPath(resolved.path);
        putMetadata(resolved.metadata);
      } else {
        applyFont(resolved);
      }
      setError(null);
    } catch (failure) {
      setError(messageOf(failure));
    }
  };

  const applyPending = () => {
    const pending = pendingRef.current;
    if (!unknownMissing || !pending) return;
    unknownRef.current = null;
    setUnknownMissing(null);
    applyFont(pending);
  };

  const familyEntries = (current: TextFontMetadata | null) =>
    fonts.filter(
      (entry) => current && entry.metadata && entry.metadata.faceName.toLowerCase() === current.faceName.toLowerCase(),
    );

  const toggleFaces = async (
    choose: (entry: EmbossFontEntry, current: TextFontMetadata) => boolean,
    fallback: Partial<TextFontProp>,
  ) => {
    const current = metadataRef.current;
    const base = settingsRef.current;
    if (!plater || !current || !base) return;
    const entry = familyEntries(current).find((candidate) => choose(candidate, current));
    if (entry) {
      const resolved = await resolvePath(entry.path);
      if (resolved)
        applyFont(resolved, { ...base, style: { ...base.style, prop: { ...base.style.prop, ...fallback } } });
      return;
    }
    putSettings({ ...base, style: { ...base.style, prop: { ...base.style.prop, ...fallback } } });
  };

  const toggleBold = async () => {
    const current = metadataRef.current;
    const base = settingsRef.current;
    if (!current || !base) return;
    if (base.style.prop.boldness !== null || current.bold)
      await toggleFaces((entry, cur) => entry.metadata?.bold === false && cur.bold, { boldness: null });
    else await toggleFaces((entry) => entry.metadata?.bold === true, { boldness: 20 });
  };

  const toggleItalic = async () => {
    const current = metadataRef.current;
    const base = settingsRef.current;
    if (!current || !base) return;
    if (base.style.prop.skew !== null || current.italic)
      await toggleFaces((entry, cur) => entry.metadata?.italic === false && cur.italic, { skew: null });
    else await toggleFaces((entry) => entry.metadata?.italic === true, { skew: 0.2 });
  };

  const done = async () => {
    try {
      await flush();
      onClose();
    } catch (failure) {
      setError(messageOf(failure));
    }
  };

  const reset = async () => {
    if (!plater || !settings) return;
    const defaults = defaultEmbossSettings(DEFAULT_EMBOSS_FONT);
    const resolved = await ensureEmbossFont(plater, defaults.style);
    if (!resolved) return;
    applyFont(resolved, { ...settings, depth: defaults.depth, style: defaults.style });
  };

  const changeType = async (nextType: Operation) => {
    if (!target || !settings || changingType) return;
    await flushRef.current();
    setPendingType(nextType);
    setChangingType(true);
    try {
      const next = await changeEmbossOperation(target, nextType);
      if (next) putTarget(next);
      setError(null);
    } catch (failure) {
      setError(messageOf(failure));
    } finally {
      setPendingType(null);
      setChangingType(false);
    }
  };

  const prop = settings?.style.prop;
  const unknown = unknownMissing !== null;
  const disabled = !ready || unknown;
  const targetIndices = target ? resolveEmbossTarget(target, scene) : null;
  const sceneType: Operation =
    targetIndices && scene?.objects[targetIndices.object]?.volumes[targetIndices.volume]?.type
      ? (scene.objects[targetIndices.object].volumes[targetIndices.volume].type as Operation)
      : "ModelPart";
  const currentType = pendingType ?? sceneType;
  const modelParts =
    targetIndices && scene?.objects[targetIndices.object]
      ? scene.objects[targetIndices.object].volumes.filter(({ type }) => type === "ModelPart").length
      : 0;
  const onlyPart = sceneType === "ModelPart" && modelParts <= 1;
  const operations = mode === "simple" ? OPERATIONS.slice(0, 2) : OPERATIONS;
  const multiline = (settings?.text.match(/\n/g)?.length ?? 0) > 0;
  const setFromSurface = async (value: number | null) => {
    const base = settingsRef.current;
    if (!plater || !targetRef.current || !base) return;
    const previous = base.fromSurface ?? null;
    const next = { ...base, fromSurface: value };
    appliedRef.current = JSON.stringify(next);
    putSettings(next);
    try {
      await setEmbossFromSurface(targetRef.current, value, previous);
      setError(null);
    } catch (failure) {
      appliedRef.current = JSON.stringify(base);
      putSettings(base);
      setError(messageOf(failure));
    }
  };
  const update = (change: Partial<TextVolumeSettings>) => {
    if (settings) putSettings({ ...settings, ...change });
  };
  const updateProp = (change: Partial<TextFontProp>) => {
    if (settings)
      putSettings({ ...settings, style: { ...settings.style, prop: { ...settings.style.prop, ...change } } });
  };

  return {
    fonts,
    settings,
    metadata,
    unknownMissing,
    pendingPath,
    missingChars: unknownMissing || !settings ? "" : missingChars,
    ready,
    error,
    changingType,
    prop,
    bold: (prop?.boldness ?? null) !== null || metadata?.bold === true,
    italic: (prop?.skew ?? null) !== null || metadata?.italic === true,
    unknown,
    disabled,
    currentType,
    onlyPart,
    operations,
    multiline,
    update,
    updateProp,
    setFromSurface,
    selectFont,
    addFont,
    applyPending,
    toggleBold,
    toggleItalic,
    done,
    reset,
    changeType,
  };
}
