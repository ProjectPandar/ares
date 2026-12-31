import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";

export type LayerTickDialog = { kind: "custom"; text: string } | { kind: "jump" };

/**
 * The slider's Custom G-code modal (`render_input_custom_gcode`, IMSlider.cpp:1332-1409) and
 * Jump to layer modal (`render_go_to_layer_dialog`, :1414-1505, `do_go_to_layer` :1410-1413).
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
  const modal = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLTextAreaElement & HTMLInputElement>(null);
  const [custom, setCustom] = useState(dialog.kind === "custom" ? dialog.text : "");
  const [layerText, setLayerText] = useState("");
  useEffect(() => {
    modal.current!.showModal();
  }, []);
  const close = () => {
    modal.current!.close();
    onClose();
  };
  if (dialog.kind === "custom") {
    const submit = () => {
      if (custom.length === 0) return;
      onCustom(custom);
      close();
    };
    return (
      <dialog
        ref={modal}
        className="dialog layer-tick-dialog"
        aria-labelledby="layer-tick-custom-title"
        onCancel={(event) => {
          event.preventDefault();
          close();
        }}
      >
        <DialogHeader id="layer-tick-custom-title" title="Custom G-code" close={close} />
        <div className="dialog-body">
          <p>Enter Custom G-code used on current layer:</p>
          <textarea
            ref={input}
            autoFocus
            aria-label="Custom G-code"
            maxLength={1023}
            rows={6}
            value={custom}
            onChange={(event) => setCustom(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.shiftKey) {
                event.preventDefault();
                submit();
              }
            }}
          />
        </div>
        <footer className="dialog-footer">
          <button className="button" type="button" onClick={close}>
            Cancel
          </button>
          <button className="button primary" type="button" disabled={custom.length === 0} onClick={submit}>
            OK
          </button>
        </footer>
      </dialog>
    );
  }
  const last = zs.length;
  const number = Number(layerText);
  const valid =
    layerText.length > 0 && [...layerText].every((char) => char >= "0" && char <= "9") && number >= 1 && number <= last;
  const submit = () => {
    if (!valid) return;
    onJump(Math.max(0, Math.min(last - 1, number - 1)));
    close();
  };
  return (
    <dialog
      ref={modal}
      className="dialog layer-tick-dialog"
      aria-labelledby="layer-tick-jump-title"
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
    >
      <DialogHeader id="layer-tick-jump-title" title="Jump to layer" close={close} />
      <div className="dialog-body">
        <p>{`Please enter the layer number. (1 - ${last}):`}</p>
        <input
          ref={input}
          autoFocus
          aria-label="Layer number"
          inputMode="numeric"
          value={layerText}
          onChange={(event) => setLayerText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              submit();
            }
          }}
        />
      </div>
      <footer className="dialog-footer">
        <button className="button" type="button" onClick={close}>
          Cancel
        </button>
        <button className="button primary" type="button" disabled={!valid} onClick={submit}>
          OK
        </button>
      </footer>
    </dialog>
  );
}
