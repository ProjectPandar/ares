import { useEffect, useRef, useState } from "react";
import { projectStem } from "../state/fileNames";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

/** `Plater::close_with_confirm`: the unsaved-project question with "Remember my choice." */
export function CloseProjectDialog() {
  const prompt = useApp((state) => state.closeProjectPrompt);
  const dialog = useRef<HTMLDialogElement>(null);
  const remember = useRef(false);
  useEffect(() => {
    if (prompt) dialog.current!.showModal();
  }, [prompt]);
  if (!prompt) return null;
  return (
    <dialog
      ref={dialog}
      className="dialog"
      role="alertdialog"
      aria-labelledby="close-project-title"
      onCancel={(event) => {
        event.preventDefault();
        prompt("cancel", false);
      }}
    >
      <DialogHeader id="close-project-title" title="Ares - Save" />
      <div className="dialog-body">
        <p>The current project has unsaved changes. Would you like to save before continuing?</p>
        <label className="check">
          <input type="checkbox" onChange={(event) => (remember.current = event.target.checked)} />
          <span>Remember my choice.</span>
        </label>
      </div>
      <div className="dialog-footer">
        <button className="button" onClick={() => prompt("cancel", false)}>
          Cancel
        </button>
        <button className="button" onClick={() => prompt("discard", remember.current)}>
          No
        </button>
        <button className="button primary" onClick={() => prompt("save", remember.current)}>
          Yes
        </button>
      </div>
    </dialog>
  );
}

/** Save Project as… asks for the project name before the download (`Plater::save_project(true)`). */
export function SaveProjectAsDialog() {
  const prompt = useApp((state) => state.saveAsPrompt);
  const projectName = useApp((state) => state.projectName);
  if (!prompt) return null;
  return <SaveProjectAsDialogOpen prompt={prompt} defaultName={projectStem(projectName, "Untitled")} />;
}

function SaveProjectAsDialogOpen({
  prompt,
  defaultName,
}: {
  prompt: (name: string | null) => void;
  defaultName: string;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [name, setName] = useState(defaultName);
  useEffect(() => dialog.current!.showModal(), []);
  const close = () => {
    dialog.current!.close();
    prompt(null);
  };
  const save = () => {
    const chosen = name.trim();
    if (!chosen) return;
    dialog.current!.close();
    prompt(chosen);
  };
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="save-as-title"
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
    >
      <DialogHeader id="save-as-title" title="Save file as" />
      <div className="dialog-body">
        <label className="field">
          <span>Project name</span>
          <input
            type="text"
            value={name}
            aria-label="Project name"
            onChange={(event) => setName(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") save();
            }}
          />
        </label>
      </div>
      <div className="dialog-footer">
        <button className="button" onClick={close}>
          Cancel
        </button>
        <button className="button primary" onClick={save}>
          Save
        </button>
      </div>
    </dialog>
  );
}
