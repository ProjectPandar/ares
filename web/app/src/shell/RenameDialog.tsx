import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "./DialogHeader";
import { hasIllegalNameCharacters, ILLEGAL_NAME_MESSAGE, renameObject, renamePart } from "../state/menuCommands";
import { useApp } from "../state/store";

/** `ObjectList::rename_item`'s `wxGetTextFromUser` dialog (`GUI_ObjectList.cpp:6418-6439`). */
export function RenameDialog() {
  const target = useApp((state) => state.renameDialog);
  if (!target) return null;
  return <RenameDialogBody key={`${target.object}:${target.volume ?? "object"}`} target={target} />;
}

function RenameDialogBody({ target }: { target: NonNullable<ReturnType<typeof useApp.getState>["renameDialog"]> }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [value, setValue] = useState(target.name);
  useEffect(() => dialog.current!.showModal(), []);
  const close = () => useApp.setState({ renameDialog: null });
  const confirm = () => {
    const name = value;
    close();
    if (name === "") return;
    if (hasIllegalNameCharacters(name)) {
      useApp.setState({ renameMessage: ILLEGAL_NAME_MESSAGE });
      return;
    }
    void (target.volume === undefined
      ? renameObject(target.object, name)
      : renamePart(target.object, target.volume, name));
  };
  return (
    <dialog
      ref={dialog}
      className="dialog"
      role="dialog"
      aria-labelledby="rename-title"
      onClose={(event) => {
        if (event.target === event.currentTarget) close();
      }}
    >
      <DialogHeader id="rename-title" title="Renaming" close={() => dialog.current!.close()} />
      <div className="dialog-body">
        <label className="field">
          <span>Enter new name:</span>
          <input
            type="text"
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
