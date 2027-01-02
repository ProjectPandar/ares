import type { PrimitivePrompt } from "../state/primitiveSize";
import { formatPrimitiveSize, parsePrimitiveInput } from "../state/primitiveSize";
import { useApp } from "../state/store";
import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "./DialogHeader";

/** `PrimitiveSizeDialog` (`PrimitiveSizeDialog.cpp`): dimensions in mm with uniform scaling and default saving. */
export function PrimitiveSizeDialog() {
  const prompt = useApp((state) => state.primitiveSizePrompt);
  if (!prompt) return null;
  return <Dialog key={`${prompt.shape}:${prompt.fields.map((field) => field.value).join(":")}`} prompt={prompt} />;
}

function Dialog({ prompt }: { prompt: PrimitivePrompt }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const settled = useRef(false);
  const inputs = useRef<HTMLInputElement[]>([]);
  const [texts, setTexts] = useState(() => prompt.fields.map((field) => formatPrimitiveSize(field.value)));
  const [lastValues, setLastValues] = useState(() => prompt.fields.map((field) => field.value));
  const [uniform, setUniform] = useState(false);
  const [saveDefault, setSaveDefault] = useState(false);
  const [dontShowAgain, setDontShowAgain] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => dialog.current!.showModal(), []);
  const finish = (result: Parameters<PrimitivePrompt["resolve"]>[0]) => {
    if (settled.current) return;
    settled.current = true;
    dialog.current?.close();
    prompt.resolve(result);
  };
  const change = (index: number, text: string) => {
    const next = [...texts];
    next[index] = text;
    const parsed = parsePrimitiveInput(text);
    if (uniform && parsed.ok) {
      const ratio = parsed.value / lastValues[index];
      const nextLast = [...lastValues];
      for (let other = 0; other < nextLast.length; other += 1) {
        if (other === index) continue;
        nextLast[other] *= ratio;
        next[other] = formatPrimitiveSize(nextLast[other]);
      }
      nextLast[index] = parsed.value;
      setLastValues(nextLast);
    } else if (parsed.ok) {
      const nextLast = [...lastValues];
      nextLast[index] = parsed.value;
      setLastValues(nextLast);
    }
    setTexts(next);
    setError(null);
  };
  const submit = () => {
    const values: number[] = [];
    for (let index = 0; index < texts.length; index += 1) {
      const parsed = parsePrimitiveInput(texts[index]);
      if (!parsed.ok) {
        setError(parsed.message);
        inputs.current[index]?.focus();
        inputs.current[index]?.select();
        return;
      }
      values.push(parsed.value);
    }
    finish({ values, saveDefault, dontShowAgain });
  };
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="primitive-size-title"
      onClose={() => finish(null)}
      onCancel={(event) => {
        event.preventDefault();
        finish(null);
      }}
    >
      <DialogHeader id="primitive-size-title" title={prompt.shape} close={() => finish(null)} />
      <form
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        <div className="dialog-body">
          {prompt.fields.map((field, index) => (
            <label className="field" key={field.label}>
              <span>{field.label}</span>
              <span className="field-with-unit">
                <input
                  ref={(input) => {
                    if (input) inputs.current[index] = input;
                  }}
                  type="text"
                  inputMode="decimal"
                  aria-label={field.label}
                  value={texts[index]}
                  onChange={(event) => change(index, event.target.value)}
                  onFocus={(event) => event.target.select()}
                />
                <span>mm</span>
              </span>
            </label>
          ))}
          {error && <div role="alert">{error}</div>}
          {prompt.fields.length > 1 && (
            <label className="check">
              <input
                type="checkbox"
                checked={uniform}
                title="Changing one dimension changes the others in proportion."
                onChange={(event) => setUniform(event.target.checked)}
              />
              <span>Uniform scale</span>
            </label>
          )}
          <label className="check">
            <input
              type="checkbox"
              checked={saveDefault}
              title="If enabled, these dimensions are used for this shape from now on, also when this dialog is not shown."
              onChange={(event) => setSaveDefault(event.target.checked)}
            />
            <span>Save these settings as default</span>
          </label>
          <label className="check">
            <input
              type="checkbox"
              checked={dontShowAgain}
              title="If enabled, shapes are added at their default size without asking."
              onChange={(event) => setDontShowAgain(event.target.checked)}
            />
            <span>Don't show again</span>
          </label>
        </div>
        <footer className="dialog-footer">
          <button type="button" className="button" onClick={() => finish(null)}>
            Cancel
          </button>
          <button type="submit" className="button primary">
            OK
          </button>
        </footer>
      </form>
    </dialog>
  );
}
