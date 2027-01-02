import type { ReactNode, SVGProps } from "react";

// OrcaSlicer resources/images, copied by scripts/extract-process-layout.mjs.
const ORCA_ICONS = Object.fromEntries(
  Object.entries(
    import.meta.glob<string>("../assets/orca/*.svg", { eager: true, query: "?url&no-inline", import: "default" }),
  ).map(([path, url]) => [path.slice(path.lastIndexOf("/") + 1, -4), url]),
);

export function OrcaIcon({
  name,
  size = 16,
  themePair,
  hoverPair,
}: {
  name: string;
  size?: number;
  themePair?: boolean;
  hoverPair?: boolean;
}) {
  const attributes = { width: size, height: size, alt: "", draggable: false };
  if (!themePair) return <img className="orca-icon" src={ORCA_ICONS[name]} {...attributes} />;
  return (
    <>
      <img className="orca-icon orca-icon-light" src={ORCA_ICONS[name]} aria-hidden="true" {...attributes} />
      <img className="orca-icon orca-icon-dark" src={ORCA_ICONS[`${name}_dark`]} aria-hidden="true" {...attributes} />
      {hoverPair && (
        <>
          <img
            className="orca-icon orca-icon-hover orca-icon-light"
            src={ORCA_ICONS[`${name}_hover`]}
            aria-hidden="true"
            {...attributes}
          />
          <img
            className="orca-icon orca-icon-hover orca-icon-dark"
            src={ORCA_ICONS[`${name}_dark_hover`]}
            aria-hidden="true"
            {...attributes}
          />
        </>
      )}
    </>
  );
}

function Icon({ children, ...props }: SVGProps<SVGSVGElement> & { children: ReactNode }) {
  return (
    <svg
      width="16"
      height="16"
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.3"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
      {...props}
    >
      {children}
    </svg>
  );
}

export const SunIcon = () => (
  <Icon>
    <circle cx="8" cy="8" r="3" />
    <path d="M8 1v1.5M8 13.5V15M1 8h1.5M13.5 8H15M3 3l1 1M12 12l1 1M3 13l1-1M12 4l1-1" />
  </Icon>
);
export const MoonIcon = () => (
  <Icon>
    <path d="M13.5 9.5A5.5 5.5 0 0 1 6.5 2.5a5.5 5.5 0 1 0 7 7z" />
  </Icon>
);
export const ObjectIcon = () => (
  <Icon>
    <path d="M8 1.5l5.5 3v7L8 14.5l-5.5-3v-7zM2.5 4.5L8 7.5l5.5-3M8 7.5v7" />
  </Icon>
);
export const CubeSmallIcon = () => (
  <Icon width="12" height="12">
    <path d="M8 1.5l5.5 3v7L8 14.5l-5.5-3v-7zM2.5 4.5L8 7.5l5.5-3M8 7.5v7" />
  </Icon>
);
