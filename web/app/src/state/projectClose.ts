/** `Plater::close_with_confirm` and `save_project_choise` (`Plater.cpp:19265-19305`). */
import { newProject } from "./actions";
import { mayReplaceProcess } from "./processDraft";
import { saveConfig, storedConfig } from "./persistence";
import { isProjectDirty } from "./projectDirty";
import { saveProject } from "./saveProject";
import { useApp } from "./store";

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
  if (!isProjectDirty()) return secondCheck(false);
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
  if (!(await secondCheck(saved))) return false;
  return true;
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

export async function newProjectWithConfirm() {
  if (!(await confirmUnsavedProject(() => mayReplaceProcess(undefined)))) return false;
  await newProject();
  return true;
}

export async function withUnsavedProjectConfirm(action: () => unknown) {
  if (!(await confirmUnsavedProject(() => mayReplaceProcess(undefined)))) return;
  await action();
}
