import { useEffect, useRef, useState } from "react";

export type LayerTickDialog = { kind: "custom"; text: string } | { kind: "jump" };

/**
 * The slider's Custom G-code modal (`render_input_custom_gcode`, IMSlider.cpp:1395-1465) and
 * Jump to layer modal (`render_go_to_layer_dialog`, :1467-1520, `do_go_to_layer` :1464-1468).
 */
export function LayerTickDialogs({
  zs,
  dialog,
  onCustom,
  onJump,
  onClose,
}: {
  zs: Float32Array;
  dialog: LayerTickDialog;
  onCustom: (text: string) => void;
  onJump: (layer: number) => void;
  onClose: () => void;
}) {
  const input = useRef<HTMLTextAreaElement & HTMLInputElement>(null);
  const [custom, setCustom] = useState(dialog.kind === "custom" ? dialog.text : "");
  const [layerText, setLayerText] = useState("");
  useEffect(() => {
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
      }
    };
    document.addEventListener("keydown", escape);
    return () => document.removeEventListener("keydown", escape);
  }, [onClose]);
  if (dialog.kind === "custom") {
    return (
      <div className="layer-tick-dialog" role="dialog" aria-modal="true" aria-label="Custom G-code">
        <p>Enter Custom G-code used on current layer:</p>
        <textarea
          ref={input}
          autoFocus
          aria-label="Custom G-code"
          maxLength={1023}
          rows={6}
          value={custom}
          onChange={(event) => setCustom(event.target.value)}
        />
        <div className="layer-tick-dialog-buttons">
          <button
            type="button"
            disabled={custom.length === 0}
            onClick={() => {
              onCustom(custom);
              onClose();
            }}
          >
            OK
          </button>
          <button type="button" onClick={onClose}>
            Cancel
          </button>
        </div>
      </div>
    );
  }
  const last = zs.length;
  const number = Number(layerText);
  const valid =
    layerText.length > 0 && [...layerText].every((char) => char >= "0" && char <= "9") && number >= 1 && number <= last;
  const submit = () => {
    if (!valid) return;
    onJump(Math.max(0, Math.min(last - 1, number - 1)));
    onClose();
  };
  return (
    <div className="layer-tick-dialog" role="dialog" aria-modal="true" aria-label="Jump to layer">
      <p>{`Please enter the layer number. (1 - ${last}):`}</p>
      <input
        ref={input}
        autoFocus
        aria-label="Layer number"
        inputMode="numeric"
        value={layerText}
        onChange={(event) => setLayerText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && valid) {
            event.preventDefault();
            submit();
          }
        }}
      />
      <div className="layer-tick-dialog-buttons">
        <button type="button" disabled={!valid} onClick={submit}>
          OK
        </button>
        <button type="button" onClick={onClose}>
          Cancel
        </button>
      </div>
    </div>
  );
}
