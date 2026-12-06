import { useApp } from "../state/store";

export function SliceConflictNotice() {
  const conflict = useApp((state) => (state.slice.status === "done" ? state.slice.pathConflict : undefined));
  if (!conflict) return null;
  const [first, second] = conflict.objectNames;
  return (
    <div className="notification warning" role="status">
      <p>
        Path conflict between “{first}” and “{second}” at {conflict.bottomZMm.toFixed(3)} mm.
      </p>
    </div>
  );
}
