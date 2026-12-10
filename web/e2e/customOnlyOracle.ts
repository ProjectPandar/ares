import { execFileSync } from "node:child_process";
import {
  constants,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  realpathSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname } from "node:path";

/** The vendors the GUI always installs (PresetUpdater.cpp:1063-1067), and all it has on a first run. */
const VENDORS = ["Custom", "OrcaFilamentLibrary"];

/**
 * Copies into `out` of the `profiles` entries of VENDORS: `<vendor>` and `<vendor>.<ext>`, a vendor being the stem of
 * a .json or .opc entry (vendor_names_in, utils.cpp:2050-2059). The copies are writable, so the temporary directory
 * can be removed after a store's read-only source.
 */
function copyProfiles(profiles: string, out: string) {
  const entries = readdirSync(profiles).filter((entry) =>
    VENDORS.some((vendor) => entry === vendor || entry.startsWith(`${vendor}.`)),
  );
  for (const vendor of VENDORS)
    if (!entries.includes(`${vendor}.json`) && !entries.includes(`${vendor}.opc`))
      throw new Error(`${profiles} holds no ${vendor} vendor`);
  mkdirSync(out);
  execFileSync("cp", ["-rL", "--no-preserve=mode", ...entries.map((entry) => `${profiles}/${entry}`), out]);
}

/**
 * An AppDir of the official extraction `appdir` whose resources/profiles holds only VENDORS. The binary is a copy:
 * scripts/orca-parity.sh patches the interpreter of its per-job copy, and resources resolve from the binary's own
 * location (OrcaSlicer.cpp:8189-8193).
 */
function officialLane(appdir: string, root: string) {
  const tree = `${root}appdir`;
  mkdirSync(`${tree}/bin`, { recursive: true });
  mkdirSync(`${tree}/resources`);
  for (const entry of readdirSync(appdir))
    if (entry !== "bin" && entry !== "resources") symlinkSync(`${appdir}/${entry}`, `${tree}/${entry}`);
  for (const entry of readdirSync(`${appdir}/bin`))
    if (entry === "orca-slicer")
      copyFileSync(`${appdir}/bin/${entry}`, `${tree}/bin/${entry}`, constants.COPYFILE_FICLONE);
    else symlinkSync(`${appdir}/bin/${entry}`, `${tree}/bin/${entry}`);
  for (const entry of readdirSync(`${appdir}/resources`))
    if (entry !== "profiles") symlinkSync(`${appdir}/resources/${entry}`, `${tree}/resources/${entry}`);
  copyProfiles(`${appdir}/resources/profiles`, `${tree}/resources/profiles`);
  return { ORCA_APPDIR: tree, ORCA_JOB_APPDIR: `${root}appdir-job` };
}

/**
 * A stand-in for the seed-replay binary `binary`, whose resources path is compiled in (SLIC3R_FHS_RESOURCES,
 * OrcaSlicer.cpp:8181-8184): it mounts a copy of VENDORS over that path's profiles in a private user and mount
 * namespace and runs `binary` there. There is no fallback: if the namespace, the mount or the check fails, the slice
 * fails with its stderr.
 */
function seededLane(binary: string, root: string) {
  const real = realpathSync(binary);
  const profiles = `${dirname(dirname(real))}/share/OrcaSlicer/profiles`;
  if (!existsSync(`${profiles}/BBL`)) throw new Error(`the seeded OrcaSlicer resources are not at ${profiles}`);
  copyProfiles(profiles, `${root}profiles`);
  const wrapper = `${root}orca-slicer`;
  const script = [
    'mount --bind "$0" "$1" || exit',
    'if [ -e "$1/BBL" ]; then echo "Bambu Lab profiles are still installed in $1" >&2; exit 1; fi',
    'binary=$2; shift 2; exec "$binary" "$@"',
  ].join("; ");
  writeFileSync(
    wrapper,
    `#!/bin/sh\nexec unshare --user --map-root-user --mount --propagation private sh -c '${script}' "${root}profiles" "${profiles}" "${real}" "$@"\n`,
    { mode: 0o755 },
  );
  return { ORCA_REPLAY_BIN: wrapper };
}

const lanes = new Map<"official" | "seeded", Record<string, string>>();

/**
 * The environment that runs `leg`'s OrcaSlicer, at `source`, with only Custom and OrcaFilamentLibrary installed, as
 * the GUI is on a first run; built once per process under the temporary directory.
 */
export function customOnlyLane(leg: "official" | "seeded", source: string) {
  let lane = lanes.get(leg);
  if (!lane) {
    const root = `${mkdtempSync(`${tmpdir()}/ares-custom-only-${leg}-`)}/`;
    lane = leg === "official" ? officialLane(source, root) : seededLane(source, root);
    lanes.set(leg, lane);
  }
  return lane;
}
