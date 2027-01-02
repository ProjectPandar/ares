import type { BedShapeAccept, BedShapeOperation, BedShapePage, BedShapeState } from "@ares-slicer/wasm";
import { useCallback, useEffect, useRef, useState } from "react";
import { bedFileData, bedFileExists, putBedFile } from "../state/bedFiles";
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

const errorText = (error: unknown) => (error instanceof Error ? error.message : String(error));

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
  const draftsRef = useRef(drafts);
  const writeDrafts = useCallback((next: FieldDrafts) => {
    draftsRef.current = next;
    setDrafts(next);
  }, []);
  const [message, setMessage] = useState<string | null>(null);
  const [textureCheck, setTextureCheck] = useState<{ value: string; exists: boolean } | null>(null);
  const [modelCheck, setModelCheck] = useState<{ value: string; exists: boolean } | null>(null);
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  const applyState = useCallback(
    (next: BedShapeState) => {
      stateRef.current = next;
      sessionId.current = next.sessionId;
      setState(next);
      writeDrafts(draftsFrom(next));
    },
    [writeDrafts],
  );

  useEffect(() => {
    const element = dialog.current!;
    if (!element.open) element.showModal();
    mounted.current = true;
    void slicer
      .bedShapeCreate(initial.current.points, initial.current.texture, initial.current.model)
      .then((created) => {
        if (mounted.current) applyState(created);
        else void slicer.bedShapeClose(created.sessionId);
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

  const request = (operation: BedShapeOperation) => {
    const sentDrafts = draftsRef.current;
    return enqueue(async () => {
      const current = stateRef.current;
      if (!current) return null;
      const response = await slicer.bedShapeRequest(current, operation);
      if (mounted.current) {
        stateRef.current = response.state;
        sessionId.current = response.state.sessionId;
        setState(response.state);
        const next = draftsFrom(response.state);
        const latest = draftsRef.current;
        const unchanged = (field: string[], fresh: string[]) =>
          field.length === fresh.length && field.every((value, index) => value === fresh[index]);
        writeDrafts({
          rectSize: unchanged(latest.rectSize, sentDrafts.rectSize) ? next.rectSize : latest.rectSize,
          rectOrigin: unchanged(latest.rectOrigin, sentDrafts.rectOrigin) ? next.rectOrigin : latest.rectOrigin,
          diameter: latest.diameter === sentDrafts.diameter ? next.diameter : latest.diameter,
        });
        setMessage(response.message);
      }
      return response;
    });
  };

  useEffect(() => {
    const value = state?.texture;
    if (!value) return;
    let alive = true;
    void bedFileExists(value)
      .then((exists) => {
        if (alive) setTextureCheck({ value, exists });
      })
      .catch((error) => {
        if (alive) {
          setTextureCheck({ value, exists: false });
          setMessage(errorText(error));
        }
      });
    return () => {
      alive = false;
    };
  }, [state?.texture]);

  useEffect(() => {
    const value = state?.model;
    if (!value) return;
    let alive = true;
    void bedFileExists(value)
      .then((exists) => {
        if (alive) setModelCheck({ value, exists });
      })
      .catch((error) => {
        if (alive) {
          setModelCheck({ value, exists: false });
          setMessage(errorText(error));
        }
      });
    return () => {
      alive = false;
    };
  }, [state?.model]);

  const textureExists = !state?.texture || textureCheck?.value !== state.texture ? true : textureCheck.exists;
  const modelExists = !state?.model || modelCheck?.value !== state.model ? true : modelCheck.exists;

  const commitRectSize = (
    x = draftsRef.current.rectSize[0],
    y = draftsRef.current.rectSize[1],
  ): Promise<string | null> => {
    const current = stateRef.current;
    if (!current) return Promise.resolve(null);
    if (x === current.rectSizeText[0] && y === current.rectSizeText[1]) {
      return Promise.resolve(null);
    }
    return request({ op: "setRectSize", x, y }).then((response) => response?.message ?? null);
  };

  const commitRectOrigin = (
    x = draftsRef.current.rectOrigin[0],
    y = draftsRef.current.rectOrigin[1],
  ): Promise<string | null> => {
    const current = stateRef.current;
    if (!current) return Promise.resolve(null);
    if (x === current.rectOriginText[0] && y === current.rectOriginText[1]) {
      return Promise.resolve(null);
    }
    return request({ op: "setRectOrigin", x, y }).then((response) => response?.message ?? null);
  };

  const commitDiameter = (text = draftsRef.current.diameter): Promise<string | null> => {
    const current = stateRef.current;
    if (!current) return Promise.resolve(null);
    if (text === current.diameterText) return Promise.resolve(null);
    return request({ op: "setDiameter", text }).then((response) => response?.message ?? null);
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
      const { value, bytes } = await bedFileData(file);
      const current = stateRef.current;
      if (!current) return;
      const response = await slicer.bedShapeRequest(current, {
        op: kind === "texture" ? "loadTexture" : "loadModel",
        value,
      });
      if (response.message) {
        if (mounted.current) {
          applyState(response.state);
          setMessage(response.message);
        }
        return;
      }
      try {
        await putBedFile(value, bytes);
      } catch (error) {
        const restore: BedShapeOperation =
          kind === "texture"
            ? current.texture
              ? { op: "loadTexture", value: current.texture }
              : { op: "removeTexture" }
            : current.model
              ? { op: "loadModel", value: current.model }
              : { op: "removeModel" };
        const restored = await slicer.bedShapeRequest(response.state, restore);
        if (mounted.current) {
          applyState(restored.state);
          setMessage(errorText(error));
        }
        return;
      }
      if (mounted.current) {
        applyState(response.state);
        setMessage(null);
      }
    });

  const close = () => dialog.current?.close();

  const accept = async () => {
    const fieldMessages = [await commitRectSize(), await commitRectOrigin(), await commitDiameter()];
    const fieldMessage = fieldMessages.find((fieldError) => fieldError !== null);
    if (fieldMessage) {
      setMessage(fieldMessage);
      return;
    }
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
                onDraft={writeDrafts}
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
