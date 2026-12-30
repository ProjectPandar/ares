import type { BedShapeAccept, BedShapeOperation, BedShapePage, BedShapeState } from "@ares-slicer/wasm";
import { useCallback, useEffect, useRef, useState } from "react";
import { loadBedFile, saveBedFile } from "../state/bedFiles";
import { slicer } from "../state/slicer";
import { BedPreview } from "./bedShape/BedPreview";
import { type FieldDrafts, FilePanel, ShapePanel } from "./bedShape/BedShapePanels";
import "./bedShape/bedShapeDialog.css";

export type BedShapeDialogProps = {
  points: readonly (readonly [number, number])[];
  texture?: string;
  model?: string;
  /** One object (area, texture, model); `null` when the resulting shape is empty (`Tab.cpp:8770-8782`). */
  onAccept: (value: BedShapeAccept | null) => void;
  onClose: () => void;
};

const draftsFrom = (state: BedShapeState): FieldDrafts => ({
  rectSize: [...state.rectSizeText],
  rectOrigin: [...state.rectOriginText],
  diameter: state.diameterText,
});

/** Bed Shape dialog (`BedShapeDialog.cpp`, `2DBed.cpp`); it writes nothing itself. */
export function BedShapeDialog({ points, texture = "", model = "", onAccept, onClose }: BedShapeDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const mounted = useRef(true);
  const initial = useRef({ points, texture, model });
  const [state, setState] = useState<BedShapeState | null>(null);
  const stateRef = useRef<BedShapeState | null>(null);
  const sessionId = useRef<number | null>(null);
  const [drafts, setDrafts] = useState<FieldDrafts>({ rectSize: ["", ""], rectOrigin: ["", ""], diameter: "" });
  const [message, setMessage] = useState<string | null>(null);
  const [textureCheck, setTextureCheck] = useState<{ value: string; exists: boolean } | null>(null);
  const [modelCheck, setModelCheck] = useState<{ value: string; exists: boolean } | null>(null);
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  const applyState = useCallback((next: BedShapeState) => {
    stateRef.current = next;
    sessionId.current = next.sessionId;
    setState(next);
    setDrafts(draftsFrom(next));
  }, []);

  useEffect(() => {
    const element = dialog.current!;
    if (!element.open) element.showModal();
    mounted.current = true;
    void slicer
      .bedShapeCreate(initial.current.points, initial.current.texture, initial.current.model)
      .then((created) => {
        if (mounted.current) applyState(created);
      });
    return () => {
      mounted.current = false;
      if (element.open) element.close();
      if (sessionId.current !== null) {
        void slicer.bedShapeClose(sessionId.current);
        sessionId.current = null;
      }
    };
  }, [applyState]);

  const enqueue = <T,>(operation: () => Promise<T>): Promise<T> => {
    const next = queue.current.then(operation);
    queue.current = next.then(
      () => undefined,
      () => undefined,
    );
    return next;
  };

  const request = (operation: BedShapeOperation) =>
    enqueue(async () => {
      const current = stateRef.current;
      if (!current) return null;
      const response = await slicer.bedShapeRequest(current, operation);
      if (mounted.current) {
        applyState(response.state);
        setMessage(response.message);
      }
      return response;
    });

  useEffect(() => {
    const value = state?.texture;
    if (!value) return;
    let alive = true;
    void loadBedFile(value).then((bytes) => {
      if (alive) setTextureCheck({ value, exists: bytes !== undefined });
    });
    return () => {
      alive = false;
    };
  }, [state?.texture]);

  useEffect(() => {
    const value = state?.model;
    if (!value) return;
    let alive = true;
    void loadBedFile(value).then((bytes) => {
      if (alive) setModelCheck({ value, exists: bytes !== undefined });
    });
    return () => {
      alive = false;
    };
  }, [state?.model]);

  const textureExists = !state?.texture || textureCheck?.value !== state.texture ? true : textureCheck.exists;
  const modelExists = !state?.model || modelCheck?.value !== state.model ? true : modelCheck.exists;

  const commitRectSize = (x = drafts.rectSize[0], y = drafts.rectSize[1]) => {
    const current = stateRef.current;
    if (!current) return;
    if (x === current.rectSizeText[0] && y === current.rectSizeText[1]) return;
    void request({ op: "setRectSize", x, y });
  };

  const commitRectOrigin = (x = drafts.rectOrigin[0], y = drafts.rectOrigin[1]) => {
    const current = stateRef.current;
    if (!current) return;
    if (x === current.rectOriginText[0] && y === current.rectOriginText[1]) return;
    void request({ op: "setRectOrigin", x, y });
  };

  const commitDiameter = (text = drafts.diameter) => {
    const current = stateRef.current;
    if (!current) return;
    if (text === current.diameterText) return;
    void request({ op: "setDiameter", text });
  };

  const loadStl = (file: File) =>
    enqueue(async () => {
      const current = stateRef.current;
      if (!current) return;
      const bytes = new Uint8Array(await file.arrayBuffer());
      const response = await slicer.bedShapeLoadStl(current, file.name, bytes);
      if (mounted.current) {
        applyState(response.state);
        setMessage(response.message);
      }
    });

  const loadFile = (kind: "texture" | "model", file: File) =>
    enqueue(async () => {
      const value = await saveBedFile(file);
      const current = stateRef.current;
      if (!current) return;
      const response = await slicer.bedShapeRequest(current, {
        op: kind === "texture" ? "loadTexture" : "loadModel",
        value,
      });
      if (mounted.current) {
        applyState(response.state);
        setMessage(response.message);
      }
    });

  const close = () => dialog.current?.close();

  const accept = async () => {
    commitRectSize();
    commitRectOrigin();
    commitDiameter();
    const response = await request({ op: "accept" });
    if (!response) return;
    onAccept(response.accept);
    close();
  };

  return (
    <dialog
      ref={dialog}
      className="dialog bed-shape-dialog"
      aria-label="Bed Shape"
      onClose={(event) => {
        event.stopPropagation();
        onClose();
      }}
    >
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1>Bed Shape</h1>
        </div>
      </header>
      <div className="dialog-body bed-shape-body">
        {state ? (
          <>
            <div className="bed-shape-left">
              <ShapePanel
                state={state}
                drafts={drafts}
                onDraft={setDrafts}
                onCommitRectSize={commitRectSize}
                onCommitRectOrigin={commitRectOrigin}
                onCommitDiameter={commitDiameter}
                onPage={(page: BedShapePage) => {
                  setMessage(null);
                  void request({ op: "setPage", page });
                }}
                onLoadStl={(file) => {
                  setMessage(null);
                  void loadStl(file);
                }}
              />
              <FilePanel
                title="Texture"
                value={state.texture}
                exists={textureExists}
                accept=".png,.svg"
                onLoad={(file) => {
                  setMessage(null);
                  void loadFile("texture", file);
                }}
                onRemove={() => {
                  setMessage(null);
                  void request({ op: "removeTexture" });
                }}
              />
              <FilePanel
                title="Model"
                value={state.model}
                exists={modelExists}
                accept=".stl"
                onLoad={(file) => {
                  setMessage(null);
                  void loadFile("model", file);
                }}
                onRemove={() => {
                  setMessage(null);
                  void request({ op: "removeModel" });
                }}
              />
              {message && (
                <p className="notice bed-shape-message" role="alert">
                  {message}
                </p>
              )}
            </div>
            <BedPreview shape={state.shape} />
          </>
        ) : (
          <p className="bed-shape-loading">Loading...</p>
        )}
      </div>
      <footer className="dialog-footer">
        <button className="button" type="button" onClick={close}>
          Cancel
        </button>
        <button className="button primary" type="button" disabled={!state} onClick={() => void accept()}>
          OK
        </button>
      </footer>
    </dialog>
  );
}
