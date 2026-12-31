import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import type { CadImportOptions } from "@ares-slicer/wasm";
import { slicer } from "../state/slicer";
import {
  importStepFile,
  parseDeflection,
  savedStepImportOptions,
  saveStepImportDefaults,
  STEP_ANGLE_MAX,
  STEP_ANGLE_MIN,
  STEP_ANGLE_STEP,
  STEP_LINEAR_MAX,
  STEP_LINEAR_MIN,
  STEP_LINEAR_STEP,
} from "../state/stepImport";
import { DialogHeader } from "./DialogHeader";

const WIKI_URL = "https://www.orcaslicer.com/wiki/import_export#step";

interface PreviewTarget {
  linear: number;
  angle: number;
}

type PreviewResult =
  | { target: PreviewTarget; status: "ready"; count: number }
  | { target: PreviewTarget; status: "error"; message: string };

const toSlider = (value: number, step: number) => Math.max(1, Math.min(100, Math.round(value / step)));

/**
 * OrcaSlicer `StepMeshDialog` (`OrcaSlicer/src/slic3r/GUI/StepMeshDialog.{hpp,cpp}`):
 * deflection sliders/inputs, split-compound toggle, live facet count preview, and default saving.
 */
export function StepMeshDialog({
  file,
  onClose,
  onConfirm,
}: {
  file: { name: string; bytes: Uint8Array };
  onClose: () => void;
  onConfirm?: (file: { name: string; bytes: Uint8Array }, options: CadImportOptions) => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [initial] = useState(savedStepImportOptions);

  const [linearText, setLinearText] = useState(initial.linearDeflection.toFixed(3));
  const [angleText, setAngleText] = useState(initial.angleDeflection.toFixed(2));
  const [linearSlider, setLinearSlider] = useState(toSlider(initial.linearDeflection, STEP_LINEAR_STEP));
  const [angleSlider, setAngleSlider] = useState(toSlider(initial.angleDeflection, STEP_ANGLE_STEP));
  const [splitCompound, setSplitCompound] = useState(initial.splitCompound);
  const [saveDefault, setSaveDefault] = useState(false);
  const [previewTarget, setPreviewTarget] = useState<PreviewTarget>({
    linear: initial.linearDeflection,
    angle: initial.angleDeflection,
  });
  const [previewResult, setPreviewResult] = useState<PreviewResult | null>(null);

  const linear = parseDeflection(linearText, STEP_LINEAR_MIN, STEP_LINEAR_MAX);
  const angle = parseDeflection(angleText, STEP_ANGLE_MIN, STEP_ANGLE_MAX);

  useEffect(() => dialog.current!.showModal(), []);

  useEffect(() => {
    let stale = false;
    void slicer
      .cadTriangleCount(file.bytes, {
        linearDeflection: previewTarget.linear,
        angleDeflection: previewTarget.angle,
      })
      .then(
        (count) => {
          if (!stale) setPreviewResult({ target: previewTarget, status: "ready", count });
        },
        (error: Error) => {
          if (!stale) setPreviewResult({ target: previewTarget, status: "error", message: error.message });
        },
      );
    return () => {
      stale = true;
    };
  }, [file.bytes, previewTarget]);

  const preview = previewResult?.target === previewTarget ? previewResult : null;

  const commitPreview = (nextLinearText = linearText, nextAngleText = angleText) => {
    const nextLinear = parseDeflection(nextLinearText, STEP_LINEAR_MIN, STEP_LINEAR_MAX);
    const nextAngle = parseDeflection(nextAngleText, STEP_ANGLE_MIN, STEP_ANGLE_MAX);
    if (nextLinear !== null && nextAngle !== null) {
      setPreviewTarget((current) =>
        current.linear === nextLinear && current.angle === nextAngle
          ? current
          : { linear: nextLinear, angle: nextAngle },
      );
    }
  };

  const onNumberKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Enter") {
      event.preventDefault();
      commitPreview();
    }
  };

  const validationError =
    linear === null
      ? "Please input a valid value (0.001 <= linear deflection <= 0.1)"
      : angle === null
        ? "Please input a valid value (0.01 <= angle deflection <= 1.0)"
        : preview?.status === "error"
          ? preview.message
          : null;

  const canSubmit = linear !== null && angle !== null && previewResult !== null && preview?.status !== "error";

  const confirm = () => {
    if (linear === null || angle === null || previewResult === null || preview?.status === "error") return;
    const options = { linearDeflection: linear, angleDeflection: angle, splitCompound };
    if (saveDefault) saveStepImportDefaults(options);
    dialog.current!.close();
    if (onConfirm) onConfirm(file, options);
    else void importStepFile(file, options);
    onClose();
  };

  const close = () => dialog.current!.close();

  return (
    <dialog
      ref={dialog}
      className="dialog"
      data-step-file={file.name}
      aria-labelledby="step-mesh-title"
      onClose={onClose}
      onKeyDown={(event) => {
        if (event.key !== "Tab") return;
        const controls = event.currentTarget.querySelectorAll<HTMLElement>(
          "button:not(:disabled), input:not(:disabled), a[href]",
        );
        const first = controls[0];
        const last = controls[controls.length - 1];
        if (event.target === (event.shiftKey ? first : last)) {
          event.preventDefault();
          (event.shiftKey ? last : first).focus();
        }
      }}
    >
      <DialogHeader id="step-mesh-title" title="STEP file import parameters" close={close} />
      <div className="dialog-body">
        <div className="stack">
          <p className="notice">
            Smaller linear and angular deflections result in higher-quality transformations but increase the processing
            time.
          </p>

          <div className="spacing-row">
            <label className="field">
              <span>Linear Deflection</span>
              <input
                type="range"
                min={1}
                max={100}
                step={1}
                value={linearSlider}
                onChange={(event) => {
                  const sliderVal = event.target.valueAsNumber;
                  setLinearSlider(sliderVal);
                  setLinearText((sliderVal * STEP_LINEAR_STEP).toFixed(3));
                }}
                onPointerUp={(event) =>
                  commitPreview((event.currentTarget.valueAsNumber * STEP_LINEAR_STEP).toFixed(3), angleText)
                }
                onKeyUp={(event) =>
                  commitPreview((event.currentTarget.valueAsNumber * STEP_LINEAR_STEP).toFixed(3), angleText)
                }
              />
            </label>
            <label className="field">
              <span>mm</span>
              <input
                type="number"
                aria-label="Linear Deflection value"
                min={STEP_LINEAR_MIN}
                max={STEP_LINEAR_MAX}
                step={STEP_LINEAR_STEP}
                value={linearText}
                onChange={(event) => {
                  const next = event.target.value;
                  setLinearText(next);
                  const parsed = parseDeflection(next, STEP_LINEAR_MIN, STEP_LINEAR_MAX);
                  if (parsed !== null) setLinearSlider(toSlider(parsed, STEP_LINEAR_STEP));
                }}
                onBlur={() => commitPreview()}
                onKeyDown={onNumberKeyDown}
              />
            </label>
          </div>

          <div className="spacing-row">
            <label className="field">
              <span>Angle Deflection</span>
              <input
                type="range"
                min={1}
                max={100}
                step={1}
                value={angleSlider}
                onChange={(event) => {
                  const sliderVal = event.target.valueAsNumber;
                  setAngleSlider(sliderVal);
                  setAngleText((sliderVal * STEP_ANGLE_STEP).toFixed(2));
                }}
                onPointerUp={(event) =>
                  commitPreview(linearText, (event.currentTarget.valueAsNumber * STEP_ANGLE_STEP).toFixed(2))
                }
                onKeyUp={(event) =>
                  commitPreview(linearText, (event.currentTarget.valueAsNumber * STEP_ANGLE_STEP).toFixed(2))
                }
              />
            </label>
            <label className="field">
              <span>rad</span>
              <input
                type="number"
                aria-label="Angle Deflection value"
                min={STEP_ANGLE_MIN}
                max={STEP_ANGLE_MAX}
                step={STEP_ANGLE_STEP}
                value={angleText}
                onChange={(event) => {
                  const next = event.target.value;
                  setAngleText(next);
                  const parsed = parseDeflection(next, STEP_ANGLE_MIN, STEP_ANGLE_MAX);
                  if (parsed !== null) setAngleSlider(toSlider(parsed, STEP_ANGLE_STEP));
                }}
                onBlur={() => commitPreview()}
                onKeyDown={onNumberKeyDown}
              />
            </label>
          </div>

          {validationError && (
            <p className="notice error" role="alert">
              {validationError}
            </p>
          )}

          <label className="check">
            <input
              type="checkbox"
              checked={splitCompound}
              onChange={(event) => setSplitCompound(event.target.checked)}
            />
            <span>Split compound and compsolid into multiple objects</span>
          </label>

          <div className="step-facet-row">
            <span>Number of triangular facets:</span>
            <strong data-testid="step-facet-count">
              {previewResult === null
                ? "Loading STEP reader…"
                : preview === null
                  ? "Calculating, please wait..."
                  : preview.status === "ready"
                    ? String(preview.count)
                    : "—"}
            </strong>
          </div>

          <label
            className="check"
            title="If enabled, the values above are stored as the defaults used for future STEP imports (and shown in Preferences)."
          >
            <input type="checkbox" checked={saveDefault} onChange={(event) => setSaveDefault(event.target.checked)} />
            <span>Save these settings as default</span>
          </label>
        </div>
      </div>
      <footer className="dialog-footer">
        <a
          className="button step-wiki-link"
          href={WIKI_URL}
          target="_blank"
          rel="noreferrer"
          title={`Wiki Guide\n${WIKI_URL}`}
        >
          Wiki Guide
        </a>
        <button type="button" className="button" onClick={close}>
          Cancel
        </button>
        <button type="button" className="button primary" disabled={!canSubmit} onClick={confirm}>
          OK
        </button>
      </footer>
    </dialog>
  );
}
