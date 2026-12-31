import { notifications } from "../../app/src/notifications/center";
import { setBackupFailureHandler, storeBackup, type BackupWrite } from "../../app/src/state/backupStore";

let forgetCalls = 0;
const api = {
  storeBackup(write: BackupWrite) {
    return storeBackup(write);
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
