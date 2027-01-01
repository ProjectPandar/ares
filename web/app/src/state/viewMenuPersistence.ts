import { saveConfig } from "./persistence";
import { useApp } from "./store";

/** `show_imex_toolhead_boxes` (`MainFrame.cpp:3502-3523`): the View menu toolhead box switch. */
export function setShowImexToolheadBoxes(show: boolean) {
  saveConfig({ showImexToolheadBoxes: show });
  useApp.setState({ showImexToolheadBoxes: show });
}
