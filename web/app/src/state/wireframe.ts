import { create } from "zustand";

/** `Plater::toggle_show_wireframe` (`Plater.cpp:24162`): off at start, not saved. */
export const useWireframe = create<{ show: boolean }>(() => ({ show: false }));

export function toggleShowWireframe() {
  useWireframe.setState({ show: !useWireframe.getState().show });
}
