import type { PlaterSession } from "./wasm/ares_wasm.js";

/** Calls `PlaterSession::centerOfMassMarkers` with the selected filament densities. */
export function platerCenterOfMass(session: PlaterSession, densities: readonly number[]) {
  return session.centerOfMassMarkers(new Float64Array(densities));
}
