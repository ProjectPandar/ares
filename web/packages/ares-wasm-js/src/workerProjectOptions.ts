import type { NozzleCountRequest } from "./nozzleCount.js";
import { sessionFor } from "./platerEdit.js";
import type { PlaterProjectOptionRequest } from "./purgeMode.js";
import type { PlaterSession, PresetCatalog } from "./wasm/ares_wasm.js";
import { catalogHandleFor } from "./workerCatalog.js";
import { handleNozzleCount } from "./workerNozzleCount.js";
import { handlePurgeMode } from "./workerPurgeMode.js";

/** The plater's project option requests: flushing volumes, purge mode and nozzle count. */
export function handleProjectOption(
  request: PlaterProjectOptionRequest | NozzleCountRequest,
  sessions: Map<number, PlaterSession>,
  catalogs: Map<number, PresetCatalog>,
): unknown {
  switch (request.kind) {
    case "platerPurgeMode":
    case "printerPurgeMode":
      return handlePurgeMode(request, sessions);
    case "platerNozzleCount":
    case "printerNozzleCount":
    case "chooseNozzleCount":
      return handleNozzleCount(request, sessions);
    case "platerFlushingVolumes": {
      const { sessionId, route } = request;
      const session = sessionFor(sessionId, sessions);
      const data =
        "overrides" in route
          ? session.flushingVolumes(JSON.stringify(route.overrides))
          : session.flushingVolumesWithProfiles(
              catalogHandleFor(route.catalog, catalogs),
              JSON.stringify(route.selection),
              JSON.stringify(route.options),
            );
      return JSON.parse(data);
    }
  }
}
