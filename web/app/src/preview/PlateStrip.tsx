import { openAllPlatesStats } from "../state/actions";
import { allPlatesState } from "../state/allPlatesState";
import { selectPlate } from "../state/plates";
import { useApp } from "../state/store";

/**
 * The Preview's plate toolbar (`GLCanvas3D::_render_imgui_select_plate_toolbar`): the all-plates
 * statistics item when more than one plate is non-empty (`:7822-7831,10623-10661`), then each plate's
 * thumbnail with its number, marked while it has no slice; a click selects the plate.
 */
export function PlateStrip() {
  const plates = useApp((state) => state.scene!.plates);
  const thumbnails = useApp((state) => state.plateThumbnails);
  const currentPlate = useApp((state) => state.currentPlate);
  const plateSlices = useApp((state) => state.plateSlices);
  const plateErrors = useApp((state) => state.plateErrors);
  const allPlatesStats = useApp((state) => state.allPlatesStats);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const stats = allPlatesState({ plates, plateSlices, plateErrors, selected: allPlatesStats, slicing });
  const statsLabel =
    stats.state === "sliced"
      ? ["All Plates", "Stats"]
      : stats.state === "failed"
        ? ["Failed", `${stats.slicedCount} / ${stats.total}`]
        : [slicing ? `Slicing: ${currentPlate + 1}` : "Slice all", `${stats.slicedCount} / ${stats.total}`];
  return (
    <nav className="plate-strip" aria-label="Plates">
      {stats.showItem && (
        <button
          type="button"
          className="plate-stats"
          data-testid="all-plates-stats-button"
          aria-label="Statistics of All Plates"
          aria-pressed={stats.selected}
          disabled={slicing || stats.state === "failed"}
          onClick={() => void openAllPlatesStats()}
        >
          <span>{statsLabel[0]}</span>
          <span>{statsLabel[1]}</span>
        </button>
      )}
      {plates.map((plate, index) => {
        const sliced = index in plateSlices;
        return (
          <button
            key={plate.id}
            className="plate-thumb"
            aria-current={!stats.selected && index === currentPlate}
            aria-label={`Plate ${index + 1}`}
            title={sliced ? `Plate ${index + 1}` : `Plate ${index + 1} · not sliced`}
            onClick={() => void selectPlate(index)}
          >
            {thumbnails[index] && <img src={thumbnails[index]} alt="" draggable={false} />}
            <span className="plate-thumb-index">{index + 1}</span>
            {!sliced && <span className="plate-thumb-status">Not sliced</span>}
          </button>
        );
      })}
    </nav>
  );
}
