import type { WipeTowerNotice } from "@ares-slicer/wasm";

let nextWipeTowerNoticeId = 0;

/** NotificationManager::activate_existing: the same text replaces the notice still shown. */
export function mergeWipeTowerNotices(
  current: readonly (WipeTowerNotice & { id: number })[],
  incoming: readonly WipeTowerNotice[],
) {
  const notices = [...current];
  for (const notice of incoming) {
    const index = notices.findIndex((item) => item.text === notice.text);
    if (index === -1) {
      notices.push({ ...notice, id: ++nextWipeTowerNoticeId });
    } else {
      notices[index] = { ...notice, id: notices[index].id };
    }
  }
  return notices;
}
