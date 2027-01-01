let latest = 0;

/** One monotonic request counter shared by the cutting and painting section views. */
export function nextSectionToken(): number {
  latest += 1;
  return latest;
}
