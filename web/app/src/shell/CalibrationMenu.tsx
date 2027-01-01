import { useRouterState } from "@tanstack/react-router";
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { useApp } from "../state/store";

const WIKI = "https://www.orcaslicer.com/wiki/calibration_guide";

interface Row {
  label: string;
  title: string;
  run?: () => void;
  submenu?: Row[];
}

/**
 * MainFrame's Calibration menu (`MainFrame.cpp:3688-3742,3793-3846`): the original item names and
 * order; Temperature and Pressure advance run in slices 1-2, the remaining calibration prints
 * keep their native labels disabled until their slices land. Calibration Guide opens the original wiki URL.
 */
export function CalibrationMenu() {
  const [open, setOpen] = useState(false);
  const [submenu, setSubmenu] = useState(false);
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const { engine, loadingFile, slice } = useApp();
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const prepare = pathname === "/prepare";
  const usable = prepare && engine === "ready" && !loadingFile && slice.status !== "slicing";
  useEffect(() => {
    if (!open) return;
    const close = (event: Event) => {
      if (event instanceof KeyboardEvent ? event.key === "Escape" : !root.current?.contains(event.target as Node))
        setOpen(false);
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close);
    };
  }, [open]);
  const items: Row[] = [
    {
      label: "Temperature",
      title: "Temperature Calibration",
      run: usable ? () => useApp.setState({ calibrationDialog: "temperature" }) : undefined,
    },
    {
      label: "Max flowrate",
      title: "Max flowrate",
      run: usable ? () => useApp.setState({ calibrationDialog: "maxFlow" }) : undefined,
    },
    {
      label: "Pressure advance",
      title: "Pressure advance",
      run: usable ? () => useApp.setState({ calibrationDialog: "pressureAdvance" }) : undefined,
    },
    {
      label: "Flow ratio",
      title: "Flow Rate Calibration",
      run: usable ? () => useApp.setState({ calibrationDialog: "flowRate" }) : undefined,
    },
    {
      label: "Retraction",
      title: "Retraction",
      run: usable ? () => useApp.setState({ calibrationDialog: "retraction" }) : undefined,
    },
    {
      label: "Cornering",
      title: "Cornering calibration",
      run: usable ? () => useApp.setState({ calibrationDialog: "cornering" }) : undefined,
    },
    {
      label: "Input Shaping",
      title: "Input Shaping",
      submenu: [
        {
          label: "Input Shaping Frequency",
          title: "Input Shaping Frequency",
          run: usable ? () => useApp.setState({ calibrationDialog: "inputShapingFreq" }) : undefined,
        },
        {
          label: "Input Shaping Damping/zeta factor",
          title: "Input Shaping Damping/zeta factor",
          run: usable ? () => useApp.setState({ calibrationDialog: "inputShapingDamp" }) : undefined,
        },
      ],
    },
    {
      label: "VFA",
      title: "VFA",
      run: usable ? () => useApp.setState({ calibrationDialog: "vfa" }) : undefined,
    },
    { label: "Calibration Guide", title: "Calibration Guide", run: () => window.open(WIKI, "_blank", "noopener") },
  ];
  const pick = (row: Row) => () => {
    setOpen(false);
    setSubmenu(false);
    row.run?.();
  };
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Tab") setOpen(false);
  };
  return (
    <div ref={root} className="file-menu">
      <button
        ref={button}
        className="bar-button"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        title="Calibration"
      >
        Calibration
      </button>
      {open && (
        <div className="context-menu" role="menu" aria-label="Calibration" onKeyDown={onKeyDown}>
          {items.map((row) =>
            row.submenu ? (
              <div key={row.label} role="none" className="file-submenu">
                <button
                  type="button"
                  role="menuitem"
                  aria-label={row.label}
                  title={row.title}
                  aria-haspopup="menu"
                  aria-expanded={submenu}
                  aria-disabled={row.submenu.some((child) => child.run) ? undefined : true}
                  onPointerEnter={() => setSubmenu(true)}
                  onClick={() => setSubmenu(true)}
                >
                  <span className="menu-label">{row.label}</span>
                  <span className="menu-arrow" aria-hidden>
                    ›
                  </span>
                </button>
                {submenu && (
                  <div className="context-menu" role="menu" aria-label={row.label} data-submenu="true">
                    {row.submenu.map((child) => (
                      <button
                        key={child.label}
                        type="button"
                        role="menuitem"
                        aria-label={child.label}
                        title={child.title}
                        aria-disabled={child.run ? undefined : true}
                        disabled={!child.run}
                        onClick={
                          child.run
                            ? () => {
                                setOpen(false);
                                setSubmenu(false);
                                child.run?.();
                              }
                            : undefined
                        }
                      >
                        <span className="menu-label">{child.label}</span>
                      </button>
                    ))}
                  </div>
                )}
              </div>
            ) : (
              <button
                key={row.label}
                type="button"
                role="menuitem"
                aria-label={row.label}
                title={row.title}
                aria-disabled={row.run ? undefined : true}
                disabled={!row.run}
                onClick={row.run ? pick(row) : undefined}
              >
                <span className="menu-label">{row.label}</span>
              </button>
            ),
          )}
        </div>
      )}
    </div>
  );
}
