import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import type { TextureImportPainted, TextureImportRepairDecision, TexturedMatchState } from "@ares-slicer/wasm";
import { slicer } from "../state/slicer";
import { useApp } from "../state/store";
import {
  existingPhysicalHexes,
  prepareTextureMatchState,
  retargetMatch,
  type TextureImportAnswer,
  type TextureImportDialogState,
} from "../state/textureImport";
import { DialogHeader } from "./DialogHeader";
import { TextureImportMapping } from "./TextureImportMapping";
import { TexturePreview } from "./TexturePreview";
import {
  FAILURE_TEXT,
  ModalOverlay,
  ProgressOverlay,
  REPAIR_TEXT,
  SpinField,
  WARNING_TEXT,
} from "./TextureImportParts";
import "./textureImport.css";

function Dialog({ prompt }: { prompt: TextureImportDialogState }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const previousFocus = useRef<HTMLElement | null>(null);
  const settled = useRef(false);
  const cancelFlag = useRef<Int32Array | null>(null);
  const repairRef = useRef<TextureImportRepairDecision>("ask");
  const autoMergeRef = useRef(true);
  const lastCompute = useRef({ target: 0, smooth: 5, initial: true });
  const existingHexes = useMemo(() => existingPhysicalHexes(prompt.slots), [prompt.slots]);
  const [busy, setBusy] = useState(true);
  const [phase, setPhase] = useState<"computing" | "ready" | "error">("computing");
  const [painted, setPainted] = useState<TextureImportPainted | null>(null);
  const [matchState, setMatchState] = useState<TexturedMatchState | null>(null);
  const [count, setCount] = useState(4);
  const [smooth, setSmooth] = useState(5);
  const [appliedCount, setAppliedCount] = useState(0);
  const [appliedSmooth, setAppliedSmooth] = useState(5);
  const [autoMerge, setAutoMerge] = useState(true);
  const [tab, setTab] = useState<"original" | "multi">("original");
  const [overlay, setOverlay] = useState<null | "repair" | "error" | "warning">(null);
  const dirty = count !== appliedCount || smooth !== appliedSmooth;

  useEffect(() => {
    previousFocus.current = document.activeElement as HTMLElement | null;
    dialog.current!.showModal();
    void runCompute(0, 5, "ask", true);
    return () => {
      if (cancelFlag.current) Atomics.store(cancelFlag.current, 0, 1);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const finish = (answer: TextureImportAnswer | null) => {
    if (settled.current) return;
    settled.current = true;
    if (cancelFlag.current) Atomics.store(cancelFlag.current, 0, 1);
    const previous = previousFocus.current;
    prompt.resolve(answer);
    queueMicrotask(() => previous?.focus());
  };

  const runCompute = async (target: number, level: number, repair: TextureImportRepairDecision, initial: boolean) => {
    if (settled.current) return;
    lastCompute.current = { target, smooth: level, initial };
    repairRef.current = repair;
    const flag =
      typeof SharedArrayBuffer === "function"
        ? new Int32Array(new SharedArrayBuffer(4))
        : new Int32Array(new ArrayBuffer(4));
    cancelFlag.current = flag;
    setBusy(true);
    setPhase("computing");
    await new Promise((resolve) => setTimeout(resolve, 1500));
    if (settled.current) return;
    try {
      const result = await slicer.textureImport.compute(
        prompt.handleId,
        { targetColors: target, smoothLevel: level, repairDecision: repair },
        flag,
      );
      if (settled.current) return;
      if (result.status === "cancelled") return;
      if (result.status === "needsRepair") {
        setBusy(false);
        setPhase(painted ? "ready" : "error");
        setOverlay("repair");
        return;
      }
      const nextPainted = result.painted;
      const actual = nextPainted.clusterColors.length;
      const state = await slicer.textureImport.match(prompt.handleId, existingHexes, autoMergeRef.current);
      if (settled.current) return;
      setPainted(nextPainted);
      setMatchState(state);
      if (actual >= 2 && actual <= 32) setCount(actual);
      setAppliedCount(actual);
      setAppliedSmooth(level);
      setBusy(false);
      setPhase("ready");
      setOverlay(null);
    } catch {
      if (settled.current) return;
      setBusy(false);
      setPhase(painted ? "ready" : "error");
      setOverlay(initial ? "warning" : "error");
    }
  };

  const apply = () => {
    if (busy || !painted) return;
    void runCompute(count, smooth, repairRef.current, false);
  };

  const chooseRepair = (decision: TextureImportRepairDecision) => {
    const pending = lastCompute.current;
    repairRef.current = decision;
    setOverlay(null);
    void runCompute(pending.target, pending.smooth, decision, false);
  };

  const toggleAutoMerge = async (checked: boolean) => {
    autoMergeRef.current = checked;
    setAutoMerge(checked);
    if (!painted || busy) return;
    try {
      const state = await slicer.textureImport.match(prompt.handleId, existingHexes, checked);
      if (!settled.current) setMatchState(state);
    } catch {
      // Keep the previous mapping when matching fails.
    }
  };

  const confirm = () => {
    if (dirty || busy || !painted || !matchState) return;
    finish({ kind: "confirmed", painted, state: prepareTextureMatchState(matchState) });
  };

  const titleId = `texture-import-title-${prompt.id}`;
  const originalMesh = {
    vertices: prompt.info.vertices ?? [],
    indices: prompt.info.indices ?? [],
    colors: prompt.info.originalColors ?? [],
  };
  const multiMesh = painted
    ? { vertices: painted.vertices, indices: painted.indices, colors: painted.faceColors }
    : originalMesh;
  const active = tab === "multi" && painted ? multiMesh : originalMesh;
  return (
    <dialog
      ref={dialog}
      className="dialog texture-import-dialog"
      aria-labelledby={titleId}
      onCancel={(event) => {
        event.preventDefault();
        finish({ kind: "cancelled" });
      }}
      onKeyDown={(event: KeyboardEvent<HTMLDialogElement>) => {
        if (event.key !== "Tab") return;
        const controls = event.currentTarget.querySelectorAll<HTMLElement>(
          "button:not([disabled]), input:not([disabled]), [tabindex='0']",
        );
        if (!controls.length) return;
        const first = controls[0];
        const last = controls[controls.length - 1];
        if (event.target === (event.shiftKey ? first : last)) {
          event.preventDefault();
          (event.shiftKey ? last : first).focus();
        }
      }}
    >
      <DialogHeader id={titleId} title="Import Model" close={() => finish({ kind: "cancelled" })} />
      <div className="dialog-body ti-body">
        <div className="ti-grid">
          <section className="ti-preview-panel" aria-label="Preview">
            <div className="ti-tabs" role="tablist" aria-label="Preview">
              <button
                type="button"
                role="tab"
                aria-selected={tab === "original"}
                className={`ti-tab ${tab === "original" ? "active" : ""}`}
                title="Your input texture model"
                onClick={() => setTab("original")}
              >
                Original
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={tab === "multi"}
                className={`ti-tab ${tab === "multi" ? "active" : ""}`}
                title="Processed multi-color model"
                disabled={!painted}
                onClick={() => setTab("multi")}
              >
                Multi-Color
              </button>
            </div>
            <TexturePreview mesh={active} />
          </section>
          <section className="ti-controls">
            <div className="ti-parameter">
              <div className="ti-parameter-head">
                <h2 id="ti-color-count-label">Color Count</h2>
                <div className="ti-presets">
                  {[4, 8, 16].map((preset) => (
                    <button
                      key={preset}
                      type="button"
                      className={`ti-chip ${count === preset ? "active" : ""}`}
                      disabled={busy}
                      onClick={() => {
                        setCount(preset);
                      }}
                    >
                      {preset}
                    </button>
                  ))}
                </div>
              </div>
              <div className="ti-slider-row">
                <input
                  type="range"
                  min={1}
                  max={32}
                  step={1}
                  aria-labelledby="ti-color-count-label"
                  disabled={busy}
                  value={count}
                  onChange={(event) => setCount(Number(event.target.value))}
                />
                <SpinField value={count} min={1} max={32} label="Color Count" disabled={busy} onChange={setCount} />
              </div>
            </div>
            <div className="ti-parameter">
              <div className="ti-parameter-head">
                <h2 id="ti-smooth-level-label">Smooth Level</h2>
              </div>
              <div className="ti-slider-row">
                <input
                  type="range"
                  min={0}
                  max={10}
                  step={1}
                  aria-labelledby="ti-smooth-level-label"
                  disabled={busy}
                  value={smooth}
                  onChange={(event) => setSmooth(Number(event.target.value))}
                />
                <SpinField value={smooth} min={0} max={10} label="Smooth Level" disabled={busy} onChange={setSmooth} />
              </div>
            </div>
            <div className="ti-actions-row">
              <button
                type="button"
                className="button"
                disabled={busy}
                title="Automatically determine the optimal color count only and recompute filament mapping"
                onClick={() => void runCompute(0, smooth, repairRef.current, false)}
              >
                Auto
              </button>
              <button
                type="button"
                className="button"
                disabled={busy || !painted}
                title="Convert texture to painting using the specified color count and smooth level"
                onClick={apply}
              >
                Apply
              </button>
            </div>
            {dirty && (
              <p className="ti-reminder" role="status">
                Reminder: parameters changed, click Apply to take effect
              </p>
            )}
            <div className="ti-mapping-section">
              <h2>Filament Mapping</h2>
              <label className="check ti-auto-merge">
                <input
                  type="checkbox"
                  checked={autoMerge}
                  disabled={busy || !painted}
                  title="Automatically merge identical filaments into existing filaments in the project"
                  onChange={(event) => void toggleAutoMerge(event.target.checked)}
                />
                <span>Auto-merge same filament</span>
              </label>
              {matchState && (
                <>
                  <TextureImportMapping
                    state={matchState}
                    slots={prompt.slots}
                    disabled={busy}
                    onSelect={(clusterIndex, filamentIndex) =>
                      setMatchState((current) =>
                        current ? retargetMatch(current, clusterIndex, filamentIndex) : current,
                      )
                    }
                  />
                  {matchState.dropped && (
                    <p className="ti-drop-warning" role="status">
                      The project supports up to 32 filaments. Extra filaments will be discarded.
                    </p>
                  )}
                </>
              )}
            </div>
          </section>
        </div>
        {busy && <ProgressOverlay onCancel={() => finish({ kind: "cancelled" })} />}
        {overlay === "repair" && (
          <ModalOverlay title="Mesh repair" message={REPAIR_TEXT}>
            <button type="button" className="button" onClick={() => chooseRepair("none")}>
              Import without repair
            </button>
            <button type="button" className="button primary" onClick={() => chooseRepair("repair")}>
              Repair and import
            </button>
            <button type="button" className="button" onClick={() => finish({ kind: "cancelled" })}>
              Cancel
            </button>
          </ModalOverlay>
        )}
        {overlay === "error" && (
          <ModalOverlay title="Error" message={FAILURE_TEXT}>
            <button type="button" className="button primary" onClick={() => setOverlay(null)}>
              OK
            </button>
          </ModalOverlay>
        )}
        {overlay === "warning" && (
          <ModalOverlay title="Texture Import Warning" message={WARNING_TEXT}>
            <button type="button" className="button primary" onClick={() => finish({ kind: "skipped" })}>
              OK
            </button>
          </ModalOverlay>
        )}
      </div>
      <footer className="dialog-footer ti-footer">
        <button type="button" className="button" onClick={() => finish({ kind: "cancelled" })}>
          Cancel
        </button>
        <span className="ti-footer-spacer" />
        <button
          type="button"
          className="button primary"
          disabled={dirty || busy || !painted || !matchState || phase !== "ready"}
          title={dirty ? "Reminder: parameters changed, click Apply to take effect" : undefined}
          onClick={confirm}
        >
          Confirm
        </button>
        <button
          type="button"
          className="button"
          disabled={busy}
          title="Skip filament mapping and import as a single-color model"
          onClick={() => finish({ kind: "skipped" })}
        >
          Skip Matching
        </button>
      </footer>
    </dialog>
  );
}

/** `run_textured_mesh_import_dialog` (`Plater.cpp:15786-15897`). */
export function TextureImportDialog() {
  const prompt = useApp((state) => state.textureImportDialog);
  if (!prompt) return null;
  return <Dialog key={prompt.id} prompt={prompt} />;
}
