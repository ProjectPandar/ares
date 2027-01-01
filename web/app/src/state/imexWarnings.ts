import { imexWarningsForCurrentSettings } from "./plateImex";
import { useApp } from "./store";

function warningMessage(scope: "plate" | "all", warnings: string[][]): string | null {
  if (scope === "plate") {
    const plate = useApp.getState().currentPlate;
    const lines = warnings[plate] ?? [];
    if (lines.length === 0) return null;
    return (
      `Plate ${plate + 1} has IDEX/IQEX parallel mode active with the following concerns:\n\n` +
      lines.map((line) => `• ${line}\n\n`).join("") +
      "Continue slicing?"
    );
  }
  let combined = "";
  for (const [index, lines] of warnings.entries()) {
    if (lines.length === 0) continue;
    combined += `Plate ${index + 1}:\n`;
    for (const line of lines) combined += `  • ${line}\n`;
    combined += "\n";
  }
  if (combined === "") return null;
  return `The following IDEX/IQEX parallel mode concerns were detected:\n\n${combined}Continue slicing?`;
}

/** `on_action_slice_plate` / `on_action_slice_all` warning gate (`Plater.cpp:13787-13880`). */
export async function confirmImexWarnings(scope: "plate" | "all"): Promise<boolean> {
  if (!useApp.getState().imexPreSliceWarnings) return true;
  if (useApp.getState().plateImex?.isImex === false) return true;
  const warnings = await imexWarningsForCurrentSettings();
  if (!useApp.getState().imexPreSliceWarnings) return true;
  const message = warningMessage(scope, warnings);
  if (message === null) return true;
  return new Promise((resolve) => {
    useApp.setState({
      imexWarningPrompt: {
        message,
        resolve: (answer) => {
          useApp.setState({ imexWarningPrompt: null });
          resolve(answer.proceed);
        },
      },
    });
  });
}
