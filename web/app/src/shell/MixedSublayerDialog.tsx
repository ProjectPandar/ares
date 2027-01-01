import { useEffect, useRef, useState } from "react";
import { useApp } from "../state/store";
import { saveConfig, storedConfig } from "../state/persistence";

/** Shared with variable layer height (`no_warn_mixed_sublayer_variable_layer`). */
export const MIXED_SUBLAYER_WARNING_KEY = "no_warn_mixed_sublayer_variable_layer";

export function mixedSublayerWarningSuppressed() {
  return (
    localStorage.getItem(MIXED_SUBLAYER_WARNING_KEY) === "1" || storedConfig.noWarnMixedSublayerVariableLayer === true
  );
}

export function suppressMixedSublayerWarning() {
  localStorage.setItem(MIXED_SUBLAYER_WARNING_KEY, "1");
  saveConfig({ noWarnMixedSublayerVariableLayer: true });
}

/** `MessageDialog` raised by `ObjectList::layers_editing` (GUI_ObjectList.cpp:3461-3478). */
export function MixedSublayerDialog() {
  const warning = useApp((state) => state.mixedSublayerWarning);
  const [dontShow, setDontShow] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (warning && !dialog.current!.open) dialog.current!.showModal();
  }, [warning]);
  if (!warning) return null;
  const close = () => {
    if (dontShow) suppressMixedSublayerWarning();
    useApp.setState({ mixedSublayerWarning: false });
  };
  return (
    <dialog ref={dialog} className="dialog" role="dialog" aria-label="Warning" onClose={close}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1>Warning</h1>
        </div>
      </header>
      <div className="dialog-body">
        <p className="notice">
          Using variable layer height together with mixed color sublayer may result in poor color mixing quality.
        </p>
        <label className="check">
          <input type="checkbox" checked={dontShow} onChange={(event) => setDontShow(event.target.checked)} />
          <span>Don't show again</span>
        </label>
      </div>
      <footer className="dialog-footer">
        <button
          className="button primary"
          type="button"
          onClick={() => {
            if (dontShow) suppressMixedSublayerWarning();
            useApp.setState({ mixedSublayerWarning: false });
            dialog.current!.close();
          }}
        >
          OK
        </button>
      </footer>
    </dialog>
  );
}
