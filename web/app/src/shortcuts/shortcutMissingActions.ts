import { newProjectWithConfirm } from "../state/projectClose";
import { useApp } from "../state/store";
import { shortcutHost } from "./host";
import type { ImplementedShortcutId } from "./implemented";
import type { ShortcutAction } from "./shortcutActions";

const state = () => useApp.getState();
const host = () => shortcutHost();
const path = () => window.location.hash.replace(/^#/, "") || "/prepare";

/** Actions for the shortcut rows wired after the original slice; spread into SHORTCUT_ACTIONS. */
export const MISSING_SHORTCUT_ACTIONS: Pick<
  Record<ImplementedShortcutId, ShortcutAction>,
  "NewProject" | "CollapseSidebar" | "GoToPrepare" | "GoToPreview" | "GoToDevice" | "TabNext" | "TabPrevious"
> = {
  NewProject: {
    available: () => state().slice.status !== "slicing",
    run: () => {
      void newProjectWithConfirm().then((proceed) => {
        if (proceed) void host().navigate!("/prepare");
      });
    },
  },
  CollapseSidebar: {
    available: () => !!host().toggleSidebar && (path() === "/prepare" || path() === "/preview"),
    run: () => host().toggleSidebar!(),
  },
  GoToPrepare: {
    available: () => !!host().navigate,
    run: () => host().navigate!("/prepare"),
  },
  GoToPreview: {
    available: () => !!host().navigate,
    run: () => host().navigate!("/preview"),
  },
  GoToDevice: {
    available: () => !!host().navigate && state().cloud !== null,
    run: () => host().navigate!("/devices"),
  },
  TabNext: {
    available: () => !!host().cycleTab,
    run: () => host().cycleTab!(1),
  },
  TabPrevious: {
    available: () => !!host().cycleTab,
    run: () => host().cycleTab!(-1),
  },
};
