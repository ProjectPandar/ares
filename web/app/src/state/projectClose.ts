/** `Plater::close_with_confirm` and `save_project_choise` (`Plater.cpp:19265-19305`). */
import { importFile, newProject } from "./actions";
import { isThreeMfFile } from "./modelFiles";
import { dropBackup } from "./autoBackup";
import { saveConfig, storedConfig } from "./persistence";
import { isProjectUpToDate } from "./projectDirty";
import { saveProject } from "./saveProject";
import { readRecentProject, removeRecentProject, type RecentProject } from "./recentFiles";
import { useApp } from "./store";
import { readHandle } from "./projectHandle";
import { confirmPresetChanges } from "./unsavedProject";

/** The second question, called with whether the project was just saved (`:19300-19304`). */
export type ProjectCloseCheck = (projectSaved: boolean) => Promise<boolean>;

/**
 * True when closing/loading may continue. A not-dirty project still calls the second check
 * with `false`. A remembered "yes" whose save fails counts as "No" and continues; only the
 * answer given in this dialog stops there on a failed save.
 */
export async function confirmUnsavedProject(
  secondCheck: ProjectCloseCheck = () => Promise.resolve(true),
): Promise<boolean> {
  if (isProjectUpToDate()) return secondCheck(false);
  const remembered = storedConfig.saveProjectChoice;
  const chosen = storedConfig.saveProjectChoice !== undefined;
  let answer: "save" | "discard" | "cancel";
  let remember = false;
  if (remembered === "yes") answer = "save";
  else if (remembered === "no") answer = "discard";
  else {
    const prompt = await askProjectClose();
    answer = prompt.answer;
    if (answer === "cancel") return false;
    remember = prompt.remember;
    if (remember) saveConfig({ saveProjectChoice: answer === "save" ? "yes" : "no" });
  }
  let saved = false;
  if (answer === "save") {
    saved = await saveProject();
    if (!saved && !chosen) return false;
  }
  return secondCheck(saved);
}

function askProjectClose() {
  return new Promise<{ answer: "save" | "discard" | "cancel"; remember: boolean }>((resolve) => {
    if (useApp.getState().closeProjectPrompt) {
      resolve({ answer: "cancel", remember: false });
      return;
    }
    useApp.setState({
      closeProjectPrompt: (answer, remember) => {
        useApp.setState({ closeProjectPrompt: null });
        resolve({ answer, remember });
      },
    });
  });
}

/** `Plater::new_project` (`Plater.cpp:16113-16136`). */
export async function newProjectWithConfirm() {
  if (!(await confirmUnsavedProject((saved) => confirmPresetChanges("newproject", saved)))) return false;
  const before = useApp.getState().plater;
  await newProject();
  if (useApp.getState().plater !== before) await dropBackup();
  return true;
}

/** `Plater::load_project` (`Plater.cpp:16205-16230`). */
export async function withUnsavedProjectConfirm(action: () => unknown) {
  if (!(await confirmUnsavedProject((saved) => confirmPresetChanges("openproject", saved)))) return;
  const before = useApp.getState().plater;
  await action();
  if (useApp.getState().plater !== before) await dropBackup();
}

/** `open_recent_project` (`MainFrame.cpp:4590-4618`): missing copy reports the Error and leaves the list. */
function forget(entry: RecentProject) {
  void removeRecentProject(entry.id);
  useApp.setState({ recentError: "The project is no longer available." });
}

export async function openRecentProject(entry: RecentProject) {
  let file: File | undefined;
  try {
    file = entry.handle ? await readHandle(entry.handle) : undefined;
  } catch {
    return forget(entry);
  }
  if (!file) {
    const bytes = await readRecentProject(entry.id);
    if (!bytes) return forget(entry);
    file = new File([new Uint8Array(bytes)], entry.filename, { type: "model/3mf" });
  }
  const chosen = file;
  await withUnsavedProjectConfirm(async () => {
    if (isThreeMfFile(entry.filename)) {
      await importFile(chosen, 30);
      return;
    }
    await newProject();
    await (await import("./loadFiles")).importFiles([chosen], "import");
  });
}
