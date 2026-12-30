import { useRef } from "react";
import { addModels } from "../state/modelFiles";

/** The Add Models menu item (`MenuFactory::create_default_menu`, `GUI_Factories.cpp:1717-1719`). */
export function AddModelsItem({ onClose, disabled }: { onClose: () => void; disabled?: boolean }) {
  const input = useRef<HTMLInputElement>(null);
  return (
    <>
      <button
        type="button"
        role="menuitem"
        title="Add model files to the current project"
        disabled={disabled}
        onClick={() => input.current?.click()}
      >
        <span className="menu-label">Add Models</span>
      </button>
      <input
        ref={input}
        type="file"
        accept=".stl,.oltp,.obj,.amf,.drc,.3mf,.step,.stp,.scad,.zip"
        multiple
        hidden
        onChange={(event) => {
          const files = [...(event.target.files ?? [])];
          event.target.value = "";
          if (!files.length) return;
          onClose();
          void addModels(files);
        }}
      />
    </>
  );
}
