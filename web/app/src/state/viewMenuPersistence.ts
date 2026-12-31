import { saveConfig, storedConfig } from "./persistence";
import { useApp } from "./store";

/** `show_imex_toolhead_boxes` (`MainFrame.cpp:3502-3523`): the View menu toolhead box switch. */
export function setShowImexToolheadBoxes(show: boolean) {
  saveConfig({ show_imex_toolhead_boxes: show });
  useApp.setState({ showImexToolheadBoxes: show });
}

export function showImexToolheadBoxes(): boolean {
  return storedConfig.show_imex_toolhead_boxes ?? true;
}
