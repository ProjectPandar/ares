export function TextureFooter({
  object,
  painted,
  baking,
  loading,
  slicing,
  hasLayer,
  progress,
  note,
  onBake,
  onStop,
  onClose,
}: {
  object: boolean;
  painted: boolean;
  baking: boolean;
  loading: boolean;
  slicing: boolean;
  hasLayer: boolean;
  progress: number | null;
  note: string;
  onBake: () => void;
  onStop: () => void;
  onClose: () => void;
}) {
  return (
    <div className="texture-footer">
      <div className="texture-actions">
        <button
          type="button"
          className="button texture-bake"
          disabled={!painted || baking || loading || slicing || !hasLayer}
          title={
            painted
              ? "Turn the painted height maps into real geometry. The mesh is remeshed to an even density and refined where the texture bends first, so the detail has vertices to land on - all in one step."
              : "Nothing is painted yet."
          }
          onClick={onBake}
        >
          {baking ? "Baking..." : "Bake"}
        </button>
        {baking ? (
          <button
            type="button"
            className="button texture-stop"
            title="Stops the bake. Whatever it had already finished stays on the model, and can be undone."
            onClick={onStop}
          >
            Stop
          </button>
        ) : (
          <button
            type="button"
            className="button texture-close"
            title="Closes the tool without baking. Your paint, layers and settings stay with the model."
            onClick={onClose}
          >
            Close
          </button>
        )}
      </div>
      {baking && progress !== null && (
        <div className="texture-progress" role="status">
          Baking texture displacement… {Math.max(0, Math.min(99, progress))}%
        </div>
      )}
      {object && <p className="texture-note">{note}</p>}
    </div>
  );
}
