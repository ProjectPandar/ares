import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "./DialogHeader";
import { renamePlate } from "../state/menuCommands";
import { useApp } from "../state/store";

/** `PlateNameEditDialog` (`PlateSettingsDialog.cpp:696-753`), title "Edit Plate Name". */
export function PlateNameDialog() {
  const target = useApp((state) => state.plateNameDialog);
  if (!target) return null;
  return <PlateNameDialogBody key={target.plate} target={target} />;
}

function PlateNameDialogBody({
  target,
}: {
  target: NonNullable<ReturnType<typeof useApp.getState>["plateNameDialog"]>;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [value, setValue] = useState(target.name);
  useEffect(() => dialog.current!.showModal(), []);
  const close = () => useApp.setState({ plateNameDialog: null });
  const confirm = () => {
    const name = value;
    close();
    void renamePlate(target.plate, name);
  };
  return (
    <dialog
      ref={dialog}
      className="dialog"
      role="dialog"
      aria-labelledby="plate-name-title"
      onClose={(event) => {
        if (event.target === event.currentTarget) close();
      }}
    >
      <DialogHeader id="plate-name-title" title="Edit Plate Name" close={() => dialog.current!.close()} />
      <div className="dialog-body">
        <label className="field">
          <span>Plate name</span>
          <input
            type="text"
            maxLength={250}
            value={value}
            autoFocus
            onChange={(event) => setValue(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                confirm();
              }
            }}
          />
        </label>
      </div>
      <footer className="dialog-footer">
        <button className="button" type="button" onClick={() => dialog.current!.close()}>
          Cancel
        </button>
        <button className="button primary" type="button" onClick={confirm}>
          OK
        </button>
      </footer>
    </dialog>
  );
}
