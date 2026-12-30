import type { PlaterLayout, Scene } from "@ares-slicer/wasm";
import wasmUrl from "@ares-slicer/wasm/ares_wasm_bg.wasm?url";
import { keepPaintingAfterMeshChange } from "./persistence";
import { applyRefreshed } from "./platerOps";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";
import type { SimplifyWorkerRequest, SimplifyWorkerResponse } from "./simplifyWorker";

export const DETAIL_ERRORS = [1e-3, 1e-2, 0.1, 0.5, 1.0] as const;
export const DETAIL_LABELS = ["Extra high", "High", "Medium", "Low", "Extra low"] as const;
const SIMPLIFY_NOTICE_TEXT = "Custom supports and color painting were removed before repairing.";

export interface SimplifyToolState {
  objectId: number;
  volumeId: number;
  volumeName: string;
  origCount: number;
  useCount: boolean;
  detail: number;
  maxError: number;
  ratio: number;
  wantedCount: number;
  resultCount: number | null;
  preview: { vertices: Float32Array; indices: Uint32Array } | null;
  progress: number;
  running: boolean;
  showWireframe: boolean;
  error?: string;
}

const settings = { useCount: false, detail: 4, maxError: 1.0, showWireframe: false };
let job: { cancel(): void } | null = null;
let generation = 0;
let modulePromise: Promise<WebAssembly.Module> | null = null;

function moduleOnce(): Promise<WebAssembly.Module> {
  modulePromise ??= fetch(String(wasmUrl))
    .then((response) => response.arrayBuffer())
    .then((bytes) => WebAssembly.compile(bytes));
  return modulePromise;
}

/** `fix_count_by_ratio` (`GLGizmoSimplify.cpp:729-738`) with float32 arithmetic. */
export function wantedCount(origCount: number, ratio: number): number {
  if (ratio <= 0) return origCount;
  if (ratio >= 100) return 0;
  const product = Math.fround(Math.fround(origCount) * Math.fround(100 - ratio));
  return Math.round(Math.fround(product / 100));
}

export function cancelSimplifyWorker() {
  job?.cancel();
  job = null;
  generation += 1;
}

function startPreview(
  vertices: Float32Array,
  indices: Uint32Array,
  useCount: boolean,
  ratio: number,
  maxError: number,
) {
  cancelSimplifyWorker();
  const token = generation;
  let cancelled = false;
  const worker = new Worker(new URL("./simplifyWorker.ts", import.meta.url), { type: "module" });
  let settled = false;
  const finish = () => {
    settled = true;
    worker.terminate();
    if (job?.cancel === cancel) job = null;
  };
  const cancel = () => {
    cancelled = true;
    if (!settled) finish();
  };
  job = { cancel };
  worker.onmessage = ({ data }: MessageEvent<SimplifyWorkerResponse>) => {
    if (cancelled || token !== generation || useApp.getState().simplify?.objectId === undefined) return;
    if (data.kind === "progress") {
      useApp.setState((state) => (state.simplify ? { simplify: { ...state.simplify, progress: data.percent } } : {}));
      return;
    }
    finish();
    if (data.kind === "error") {
      useApp.setState((state) =>
        state.simplify ? { simplify: { ...state.simplify, running: false, error: data.message } } : {},
      );
      return;
    }
    useApp.setState((state) => {
      const current = state.simplify;
      if (!current) return {};
      const resultCount = data.indices.length / 3;
      const next: SimplifyToolState = {
        ...current,
        preview: { vertices: data.vertices, indices: data.indices },
        resultCount,
        running: false,
        progress: 100,
        error: undefined,
      };
      if (!current.useCount && current.origCount > 0) {
        next.wantedCount = resultCount;
        next.ratio = (1 - resultCount / current.origCount) * 100;
      }
      return { simplify: next };
    });
  };
  worker.onerror = (event) => {
    if (cancelled || token !== generation) return;
    finish();
    useApp.setState((state) =>
      state.simplify
        ? { simplify: { ...state.simplify, running: false, error: event.message || "Simplify failed" } }
        : {},
    );
  };
  void moduleOnce().then(
    (module) => {
      if (cancelled || token !== generation) return;
      const request: SimplifyWorkerRequest = {
        kind: "simplify",
        module,
        vertices: vertices.slice(),
        indices: indices.slice(),
        count: useCount ? wantedCount(useApp.getState().simplify?.origCount ?? 0, ratio) : 0,
        maxError: useCount ? 3.4028235e38 : maxError,
      };
      worker.postMessage(request, [request.vertices.buffer, request.indices.buffer]);
    },
    (error: Error) => {
      if (cancelled || token !== generation) return;
      finish();
      useApp.setState((state) =>
        state.simplify ? { simplify: { ...state.simplify, running: false, error: error.message } } : {},
      );
    },
  );
}

/** Starts the tool on a volume; the ratio resets to 50 % for every newly worked volume. */
export function openSimplify(objectId: number, volumeId?: number) {
  const { scene } = useApp.getState();
  const object = scene?.objects.find(({ id }) => id === objectId);
  if (!object) return;
  const volume =
    volumeId === undefined
      ? object.volumes.length === 1
        ? object.volumes[0]
        : undefined
      : object.volumes.find(({ id }) => id === volumeId);
  if (!volume) {
    useApp.setState({
      simplifyMessage: "Simplification is currently only allowed when a single part is selected",
    });
    return;
  }
  cancelSimplifyWorker();
  const ratio = 50;
  const triangles = volume.indexCount / 3;
  const wanted = wantedCount(triangles, ratio);
  const state: SimplifyToolState = {
    objectId,
    volumeId: volume.id,
    volumeName: volume.name || `Part ${volume.id}`,
    origCount: triangles,
    useCount: settings.useCount,
    detail: settings.detail,
    maxError: settings.maxError,
    ratio,
    wantedCount: wanted,
    resultCount: null,
    preview: null,
    progress: 0,
    running: true,
    showWireframe: settings.showWireframe,
  };
  useApp.setState({
    simplify: state,
    simplifyMessage: null,
    dismissedSimplifyNotices: [...new Set([...useApp.getState().dismissedSimplifyNotices, objectId])],
    selectedObject: objectId,
    selectedInstance: null,
    filamentSelection: [{ object: objectId, volume: volumeId }],
    optionJump: null,
  });
  const vertices = scene!.positions.slice(volume.vertexOffset * 3, (volume.vertexOffset + volume.vertexCount) * 3);
  const indices = scene!.indices.slice(volume.indexOffset, volume.indexOffset + volume.indexCount);
  startPreview(vertices, indices, settings.useCount, ratio, settings.maxError);
}

export function closeSimplify() {
  cancelSimplifyWorker();
  useApp.setState({ simplify: null });
}

export function setSimplifyDetail(detail: number) {
  settings.detail = detail;
  settings.maxError = DETAIL_ERRORS[detail] ?? 1.0;
  const current = useApp.getState().simplify;
  if (!current) return;
  if (current.useCount) {
    useApp.setState({ simplify: { ...current, detail, maxError: settings.maxError } });
    return;
  }
  const next = { ...current, detail, maxError: settings.maxError, running: true, progress: 0 };
  useApp.setState({ simplify: next });
  restartFromScene(next);
}

export function setSimplifyMode(useCount: boolean) {
  settings.useCount = useCount;
  const current = useApp.getState().simplify;
  if (!current) return;
  const ratio = current.ratio;
  const next = {
    ...current,
    useCount,
    wantedCount: useCount ? wantedCount(current.origCount, ratio) : current.wantedCount,
    running: true,
    progress: 0,
  };
  useApp.setState({ simplify: next });
  restartFromScene(next);
}

export function setSimplifyRatio(ratio: number) {
  const current = useApp.getState().simplify;
  if (!current) return;
  const clamped = Math.min(100, Math.max(0, ratio));
  const next = {
    ...current,
    ratio: clamped,
    wantedCount: wantedCount(current.origCount, clamped),
    running: true,
    progress: 0,
  };
  useApp.setState({ simplify: next });
  if (next.useCount) restartFromScene(next);
}

export function setSimplifyWireframe(showWireframe: boolean) {
  settings.showWireframe = showWireframe;
  const current = useApp.getState().simplify;
  if (current) useApp.setState({ simplify: { ...current, showWireframe } });
}

function restartFromScene(state: SimplifyToolState) {
  const { scene } = useApp.getState();
  const object = scene?.objects.find(({ id }) => id === state.objectId);
  const volume = object?.volumes.find(({ id }) => id === state.volumeId);
  if (!scene || !volume) return;
  const vertices = scene.positions.slice(volume.vertexOffset * 3, (volume.vertexOffset + volume.vertexCount) * 3);
  const indices = scene.indices.slice(volume.indexOffset, volume.indexOffset + volume.indexCount);
  startPreview(vertices, indices, state.useCount, state.ratio, state.maxError);
}

export async function applySimplify() {
  const state = useApp.getState();
  const tool = state.simplify;
  const plater = state.plater;
  if (!tool || !plater || tool.running || !tool.preview) return;
  takeSnapshot(`Simplify ${tool.volumeName}`);
  try {
    const result = await plater.applySimplifiedMesh(
      tool.objectId,
      tool.volumeId,
      tool.preview.vertices,
      tool.preview.indices,
      keepPaintingAfterMeshChange(),
    );
    if (useApp.getState().plater !== plater) return;
    const refreshed = await applyRefreshed(plater, result.layout as PlaterLayout, useApp.getState().currentPlate);
    if (!refreshed) return;
    cancelSimplifyWorker();
    useApp.setState({
      simplify: null,
      ...(result.paintingRemoved ? { simplifyNotice: { id: Date.now(), text: SIMPLIFY_NOTICE_TEXT } } : {}),
      dismissedSimplifyNotices: [...new Set([...useApp.getState().dismissedSimplifyNotices, tool.objectId])],
    });
  } catch (error) {
    await discardSnapshot();
    if (useApp.getState().plater === plater)
      useApp.setState((current) =>
        current.simplify ? { simplify: { ...current.simplify, running: false, error: (error as Error).message } } : {},
      );
  }
}

/** Objects with exactly one volume and at least 1,000,000 triangles (`add_simplify_suggestion_notification`). */
export function simplifyNoticeObjects(scene: Scene | null) {
  return (
    scene?.objects.filter((object) => object.volumes.length === 1 && object.volumes[0].indexCount >= 1_000_000) ?? []
  );
}

useApp.subscribe(({ plater }, previous) => {
  if (plater === previous.plater) return;
  cancelSimplifyWorker();
  useApp.setState({ simplify: null, simplifyMessage: null, simplifyNotice: null, dismissedSimplifyNotices: [] });
});
