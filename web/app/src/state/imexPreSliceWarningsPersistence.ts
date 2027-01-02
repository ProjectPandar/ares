import { saveConfig } from "./persistence";
import { useApp } from "./store";

/** `imex_pre_slice_warnings` (`Tab.cpp:6221-6224`): AppConfig switch, on by default. */
export function setImexPreSliceWarnings(enabled: boolean) {
  saveConfig({ imexPreSliceWarnings: enabled });
  useApp.setState({ imexPreSliceWarnings: enabled });
}
