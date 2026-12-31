import { notifications } from "../../app/src/notifications/center";
import { setBackupFailureHandler, storeBackup } from "../../app/src/state/backupStore";

let forgetCalls = 0;
const api = {
  storeBackup(write: {
    owner: string;
    origin: string;
    manifest: number[];
    written: { name: string; bytes: number[] }[];
    removed: string[];
    updatedAt?: number;
  }) {
    return storeBackup({
      ...write,
      manifest: new Uint8Array(write.manifest),
      written: write.written.map((member) => ({ name: member.name, bytes: new Uint8Array(member.bytes) })),
    });
  },
  setForget() {
    forgetCalls = 0;
    setBackupFailureHandler(() => {
      forgetCalls += 1;
    });
  },
  forgetCalls: () => forgetCalls,
  notices: () =>
    notifications.getSnapshot().map((notice) => ({ type: notice.type, level: notice.level, text: notice.text })),
};
Object.assign(window, { backupStore: api });
document.querySelector("output")!.textContent = "ready";
