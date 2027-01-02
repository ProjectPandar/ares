import { useEffect } from "react";
import type { SpeedDialAction } from "./actions";

function metadata(action: SpeedDialAction) {
  return {
    id: action.id,
    title: action.title,
    source: action.source,
    group: action.group,
    kind: "command",
    input: action.input ?? "",
    icon: action.icon ?? "",
    mode: action.mode ?? "simple",
    desc: action.desc ?? "",
    full_label: action.full_label ?? "",
    wiki: false,
  };
}

/** E2E probe under `?probes=1`: the same pool metadata the page searched. */
export function useSpeedDialProbe(
  pool: readonly SpeedDialAction[],
  favourites: readonly string[],
  recents: readonly SpeedDialAction[],
  userMode: string,
  tooltipExpanded: boolean,
) {
  useEffect(() => {
    if (!new URLSearchParams(window.location.search).has("probes")) return;
    const byId = new Map(pool.map((action) => [action.id, metadata(action)]));
    (window as unknown as { speedDialProbe?: unknown }).speedDialProbe = {
      actions: pool.map(metadata),
      favourites,
      recent: recents.map((action) => byId.get(action.id) ?? metadata(action)),
      userMode,
      tooltipExpanded,
    };
  }, [pool, favourites, recents, userMode, tooltipExpanded]);
}
