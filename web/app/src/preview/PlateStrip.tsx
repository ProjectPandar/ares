import { useNavigate } from "@tanstack/react-router";
import { openAllPlatesStats } from "../state/actions";
import { allPlatesState } from "../state/allPlatesState";
import { type PlateSliceState, plateSliceState } from "../state/plateSliceState";
import { selectPlate } from "../state/plates";
import { useApp } from "../state/store";
import { OrcaIcon } from "../shell/icons";

/**
 * The Preview's plate toolbar (`GLCanvas3D::_render_imgui_select_plate_toolbar`): the all-plates
 * statistics item when more than one plate is non-empty (`:7822-7831,10623-10661`), then each plate's
 * thumbnail with its number, state fill, pill and failed mark; a click selects the plate.
 */
const PLATE_STATE_TEXT: Record<PlateSliceState["state"], (state: PlateSliceState) => string> = {
  empty: () => "Empty plate",
  unsliced: () => "Plate not sliced",
  slicing: (state: PlateSliceState) => `Slicing ${Math.floor(state.state === "slicing" ? state.percent : 0)}%`,
  sliced: () => "Plate sliced",
  failed: () => "Plate failed to slice",
} as const;

export function PlateStrip() {
  const plates = useApp((state) => state.scene!.plates);
  const thumbnails = useApp((state) => state.plateThumbnails);
  const currentPlate = useApp((state) => state.currentPlate);
  const plateSlices = useApp((state) => state.plateSlices);
  const plateErrors = useApp((state) => state.plateErrors);
  const allPlatesStats = useApp((state) => state.allPlatesStats);
  const slice = useApp((state) => state.slice);
  const slicing = slice.status === "slicing";
  const progress = slice.status === "slicing" ? (slice.progress?.percent ?? 0) : null;
  const navigate = useNavigate();
  const states = plates.map((plate, index) =>
    plateSliceState({ index, plate, plateSlices, plateErrors, slice, currentPlate }),
  );
  const stats = allPlatesState({ plates, plateSlices, plateErrors, selected: allPlatesStats, slicing });
  const statsLabel =
    stats.state === "sliced"
      ? ["All Plates", "Stats"]
      : stats.state === "failed"
        ? ["Failed", `${stats.slicedCount} / ${stats.total}`]
        : [slicing ? `Slicing: ${currentPlate + 1}` : "Slice all", `${stats.slicedCount} / ${stats.total}`];
  const statsIcon =
    stats.state === "sliced"
      ? "im_all_plates_stats"
      : stats.state === "failed"
        ? "im_all_plates_failed"
        : slicing
          ? "im_all_plates_slicing"
          : "im_all_plates_idle";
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
          <OrcaIcon name={statsIcon} size={40} />
          <span>{statsLabel[0]}</span>
          <span>{statsLabel[1]}</span>
          {stats.state !== "sliced" && (
            <span
              className={`plate-stats-bar${stats.state === "failed" ? " failed" : ""}`}
              style={
                stats.state === "failed"
                  ? undefined
                  : {
                      width: `${progress ?? (stats.total ? (stats.slicedCount / stats.total) * 100 : 0)}%`,
                    }
              }
            />
          )}
        </button>
      )}
      {plates.map((plate, index) => {
        const state = states[index]!;
        const current = !stats.selected && index === currentPlate;
        return (
          <button
            key={plate.id}
            className={`plate-thumb plate-${state.state}`}
            data-plate-state={state.state}
            data-plate-percent={state.state === "slicing" ? Math.floor(state.percent) : undefined}
            aria-current={current}
            aria-label={`Plate ${index + 1}`}
            aria-description={PLATE_STATE_TEXT[state.state](state)}
            disabled={slicing && state.state !== "failed"}
            onClick={() => {
              if (state.state === "failed") {
                void selectPlate(index).then(() => navigate({ to: "/prepare" }));
              } else if (!slicing) void selectPlate(index);
            }}
          >
            {thumbnails[index] && <img src={thumbnails[index]} alt="" draggable={false} />}
            {state.state === "slicing" && (
              <span className="plate-thumb-progress" style={{ height: `${state.percent}%` }} />
            )}
            {state.state === "failed" && (
              <span className="plate-thumb-failed" aria-hidden="true">
                !
              </span>
            )}
            <span className="plate-thumb-index">{index + 1}</span>
            {state.state === "unsliced" && <span className="plate-thumb-pill">Slice</span>}
            {state.state === "slicing" && <span className="plate-thumb-pill">{Math.floor(state.percent)}%</span>}
            {state.state === "failed" && <span className="plate-thumb-pill review">Review</span>}
          </button>
        );
      })}
    </nav>
  );
}
