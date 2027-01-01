#!/usr/bin/env bash
# Builds, tags, and prunes the versioned GHCR OCI image carrying the pinned
# OrcaSlicer v2.5.5 Nix oracle closure, official AppDir, and preset catalog so
# daily CI shards run without installing Nix or downloading the official AppImage.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
# shellcheck source=scripts/ci/oracle-image.env
source "$repo/scripts/ci/oracle-image.env"

compute_tag() {
  local hash
  hash="$(
    cd "$repo"
    {
      printf 'orca_ref=%s\nnixpkgs=%s\n' "$ORCA_REF" "$ORCA_NIXPKGS_REV"
      git ls-files -z -- .github/workflows/oracles-build.yml scripts/create-project-preset-catalog.mjs tools/chain-probe \
        scripts/ci/{build-oracle,fetch-orca-appimage,oracle-image,setup-moonraker}.sh scripts/ci/oracles.tsv \
        | xargs -0 sha256sum --
    } | sha256sum | cut -c1-12
  )"
  printf 'v2.5.5-%s\n' "$hash"
}

image_ref() {
  local tag
  tag="${ORACLE_IMAGE_TAG:-$(compute_tag)}"
  if [ -n "${ORACLE_IMAGE_DIGEST:-}" ]; then
    printf '%s:%s@%s\n' "$ORACLE_IMAGE_REPO" "$tag" "$ORACLE_IMAGE_DIGEST"
  else
    printf '%s:%s\n' "$ORACLE_IMAGE_REPO" "$tag"
  fi
}

# Creates a container of the pinned image and prints its id. A new image takes
# every program from it whose store path is still the same.
pinned_container() {
  local image="$ORACLE_IMAGE_REPO@$ORACLE_IMAGE_DIGEST"
  docker pull --quiet "$image" >&2
  docker create "$image" /nonexistent
}

# Prints the variants that the pinned image does not hold: a store path changes
# with everything its program is built from.
changed_variants() {
  local cid held variant path
  cid="$(pinned_container)"
  held="$(docker cp "$cid:/opt/ares-oracles/manifest.json" - | tar -xO | jq -r '.variants[]')"
  while IFS= read -r variant; do
    path="$(bash "$repo/scripts/ci/build-oracle.sh" --out "$variant" </dev/null)"
    grep -Fqx -- "$path" <<<"$held" || printf '%s\n' "$variant"
  done < <(bash "$repo/scripts/ci/build-oracle.sh" --list)
}

unpack_pinned() {
  local out_dir="${1:?missing directory}" cid
  cid="$(pinned_container)"
  mkdir -p "$out_dir"
  docker export "$cid" | tar -xp -C "$out_dir" nix opt
  docker rm "$cid" >/dev/null
  docker rmi "$ORACLE_IMAGE_REPO@$ORACLE_IMAGE_DIGEST" >/dev/null
}

# Updates the unpacked pinned image in --out: --variants-json names the programs
# built anew, all others stay.
stage_rootfs() {
  local variants_json="" profiles_dir="" out_dir="" appdir="" moonraker_dir="" skip_closure="0"
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --variants-json) variants_json="$2"; shift 2 ;;
      --profiles) profiles_dir="$2"; shift 2 ;;
      --out) out_dir="$2"; shift 2 ;;
      --appdir) appdir="$2"; shift 2 ;;
      --moonraker-dir) moonraker_dir="$2"; shift 2 ;;
      --skip-nix-closure) skip_closure="1"; shift ;;
      *) echo "unknown arg: $1" >&2; exit 2 ;;
    esac
  done
  [ -f "$variants_json" ] || { echo "missing --variants-json" >&2; exit 2; }
  [ -d "$profiles_dir" ] || { echo "missing --profiles" >&2; exit 2; }
  [ -d "$appdir" ] || { echo "missing --appdir" >&2; exit 2; }
  [ -x "$appdir/bin/orca-slicer" ] || { echo "missing AppImage binary" >&2; exit 2; }
  [ -d "$moonraker_dir" ] || { echo "missing --moonraker-dir" >&2; exit 2; }
  for required in 4ba6fd228/metadata.py 71f9e677b/metadata.py pillow; do
    [ -e "$moonraker_dir/$required" ] || { echo "missing Moonraker asset: $required" >&2; exit 2; }
  done
  [ -n "$out_dir" ] || { echo "missing --out" >&2; exit 2; }

  local pinned_manifest
  pinned_manifest="$(<"$out_dir/opt/ares-oracles/manifest.json")"
  chmod -R u+w "$out_dir/opt"
  rm -rf "$out_dir/opt"
  mkdir -p "$out_dir/opt/ares-oracles/appdir" "$out_dir/opt/ares-oracles/moonraker"
  cp -a "$appdir/." "$out_dir/opt/ares-oracles/appdir/"
  chmod -R a+rX "$out_dir/opt/ares-oracles/appdir"
  cp -a "$moonraker_dir/." "$out_dir/opt/ares-oracles/moonraker/"

  # Generate read-only immutable preset catalog (source-r3).
  node "$repo/scripts/create-project-preset-catalog.mjs" \
    --profiles "$profiles_dir" \
    --out "$out_dir/opt/ares-oracles/source-r3"
  chmod -R a-w "$out_dir/opt/ares-oracles/source-r3/native"

  # Copy deduplicated Nix runtime closure and hardlink identical share/OrcaSlicer files.
  PINNED_MANIFEST="$pinned_manifest" \
    python3 - "$variants_json" "$out_dir" "$ORCA_REF" "$ORCA_NIXPKGS_REV" "$skip_closure" "$repo/scripts/ci/oracles.tsv" <<'PYEOF'
import hashlib, json, os, shutil, stat, subprocess, sys
from pathlib import Path

variants_path, out_root, orca_ref, nixpkgs_rev, skip_closure, table = sys.argv[1:7]
out_root = Path(out_root)
spec = json.loads(Path(variants_path).read_text())
pinned = json.loads(os.environ["PINNED_MANIFEST"])["variants"]

programs = {}
for line in Path(table).read_text().splitlines():
    if not line or line.startswith("#"):
        continue
    name, lanes, program, _ = line.split()
    for variant in (name, f"{name}-seeded") if lanes == "two" else (name,):
        programs[variant] = program

roots = [*spec["variants"].values(), *spec.get("official_libs", [])]
spec["variants"] = {variant: pinned[variant] for variant in programs if variant not in spec["variants"]} | spec["variants"]
for store_path in set(pinned.values()) - set(spec["variants"].values()):
    stale = out_root / store_path.lstrip("/")
    for dirpath, _, _ in os.walk(stale):
        os.chmod(dirpath, stat.S_IRWXU)
    shutil.rmtree(stale)

if skip_closure == "1":
    closure = sorted(set(roots))
else:
    closure = subprocess.check_output(["nix", "path-info", "-r", *sorted(set(roots))], text=True).splitlines()

added = 0
for store_path in closure:
    src = Path(store_path)
    rel = store_path.lstrip("/")
    dst = out_root / rel
    if dst.exists() or dst.is_symlink():
        continue
    if not src.exists():
        raise SystemExit(f"missing store path: {store_path}")
    added += 1
    dst.parent.mkdir(parents=True, exist_ok=True)
    if src.is_symlink():
        os.symlink(os.readlink(src), dst)
    elif src.is_dir():
        shutil.copytree(src, dst, symlinks=True)
    else:
        shutil.copy2(src, dst)

# Every program carries the resources of OrcaSlicer (about 230 MB): hardlink the identical files.
seen_resources = {}
seen_inodes = set()
dedup_bytes = 0
for root in spec["variants"].values():
    share_dir = out_root / root.lstrip("/") / "share"
    if not share_dir.is_dir():
        continue
    for dirpath, _, filenames in os.walk(share_dir):
        for fname in filenames:
            fpath = Path(dirpath) / fname
            if fpath.is_symlink() or not fpath.is_file():
                continue
            inode = fpath.stat().st_ino
            if inode in seen_inodes:
                continue
            seen_inodes.add(inode)
            data = fpath.read_bytes()
            key_hash = (len(data), hashlib.sha256(data).hexdigest())
            prev = seen_resources.get(key_hash)
            if prev is None:
                seen_resources[key_hash] = fpath
            else:
                parent_mode = fpath.parent.stat().st_mode
                os.chmod(fpath.parent, parent_mode | 0o200)
                try:
                    os.unlink(fpath)
                    os.link(prev, fpath)
                    dedup_bytes += len(data)
                finally:
                    os.chmod(fpath.parent, parent_mode)

def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()

checksums = {}
for variant, program in programs.items():
    if program == "orca-slicer":
        continue
    store_path = spec["variants"][variant]
    base = out_root / store_path.lstrip("/")
    if not os.access(base / "bin" / program, os.X_OK):
        raise SystemExit(f"{variant} has no program bin/{program}: {base}")
    pins = list(base.glob("share/*/source-pin"))
    if [pin.read_text().strip() for pin in pins] != [orca_ref]:
        raise SystemExit(f"{variant} is not built from {orca_ref}: {base}")
    for path in (base / "bin" / program, *pins):
        checksums[f"/{path.relative_to(out_root)}"] = sha256_file(path)
for store_path in spec["variants"].values():
    base = out_root / store_path.lstrip("/")
    for rel in ("bin/orca-slicer", "bin/.orca-slicer-wrapped", "bin/gdb", "bin/patchelf"):
        candidate = base / rel
        if candidate.is_file() and not candidate.is_symlink():
            checksums[f"{store_path}/{rel}"] = sha256_file(candidate)

catalog_file = out_root / "opt/ares-oracles/source-r3/catalog.json"
catalog_sha = sha256_file(catalog_file)
checksums["/opt/ares-oracles/source-r3/catalog.json"] = catalog_sha

appdir_binary = out_root / "opt/ares-oracles/appdir/bin/orca-slicer"
if not appdir_binary.is_file() or not os.access(appdir_binary, os.X_OK):
    raise SystemExit("incomplete official OrcaSlicer AppDir")
appdir_binary_sha = sha256_file(appdir_binary)
checksums["/opt/ares-oracles/appdir/bin/orca-slicer"] = appdir_binary_sha

moonraker_root = out_root / "opt/ares-oracles/moonraker"
moonraker_files = sorted(path for path in moonraker_root.rglob("*") if path.is_file() and not path.is_symlink())
if not moonraker_files:
    raise SystemExit("staged Moonraker assets are empty")
for path in moonraker_files:
    checksums[f"/{path.relative_to(out_root).as_posix()}"] = sha256_file(path)

locale_archive = f"{spec['variants']['glibcLocales']}/lib/locale/locale-archive"
official_lib_dirs = [f"{p}/lib" for p in spec.get("official_libs", [])]

manifest = {
    "schema": "ares-ci-oracles-v1",
    "orca_ref": orca_ref,
    "nixpkgs_rev": nixpkgs_rev,
    "variants": spec["variants"],
    "official_libs": ":".join(official_lib_dirs),
    "locale_archive": locale_archive,
    "preset_catalog": {
        "dir": "/opt/ares-oracles/source-r3",
        "catalog": "/opt/ares-oracles/source-r3/catalog.json",
        "catalog_sha256": catalog_sha,
    },
    "appdir": "/opt/ares-oracles/appdir",
    "moonraker": {
        "root": "/opt/ares-oracles/moonraker",
        "metadata": {
            "current": "/opt/ares-oracles/moonraker/4ba6fd228/metadata.py",
            "legacy": "/opt/ares-oracles/moonraker/71f9e677b/metadata.py",
        },
        "pillow": "/opt/ares-oracles/moonraker/pillow",
    },
    "sha256": checksums,
    "closure_paths": len(os.listdir(out_root / "nix/store")),
    "hardlink_dedup_bytes": dedup_bytes,
}
(out_root / "opt/ares-oracles/manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
print(f"staged {added} new store paths, deduped {dedup_bytes / 1048576:.1f} MiB, {len(checksums)} verified files")
PYEOF
}

build_image() {
  local staging="" image="" source_url="https://github.com/ProjectPandar/ares"
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --staging) staging="$2"; shift 2 ;;
      --image) image="$2"; shift 2 ;;
      --source-url) source_url="$2"; shift 2 ;;
      *) echo "unknown arg: $1" >&2; exit 2 ;;
    esac
  done
  [ -d "$staging/opt/ares-oracles" ] || { echo "invalid --staging directory" >&2; exit 2; }
  [ -x "$staging/opt/ares-oracles/appdir/bin/orca-slicer" ] || { echo "staging is missing official OrcaSlicer AppDir" >&2; exit 2; }
  [ -n "$image" ] || { echo "missing --image" >&2; exit 2; }

  cat > "$staging/Dockerfile" <<EOF
FROM scratch
LABEL org.opencontainers.image.source="$source_url"
LABEL org.opencontainers.image.description="Pinned OrcaSlicer v2.5.5 CI oracle closure for Ares"
COPY nix /nix
COPY opt /opt
EOF
  docker buildx build --provenance=false --sbom=false --load -f "$staging/Dockerfile" -t "$image" "$staging"
}

prune_ghcr() {
  local owner="" package="ares/ci-oracles" keep="3" keep_tag="" keep_digest=""
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --owner) owner="$2"; shift 2 ;;
      --package) package="$2"; shift 2 ;;
      --keep) keep="$2"; shift 2 ;;
      --keep-tag) keep_tag="$2"; shift 2 ;;
      --keep-digest) keep_digest="$2"; shift 2 ;;
      *) echo "unknown arg: $1" >&2; exit 2 ;;
    esac
  done
  [ -n "$owner" ] || { echo "missing --owner" >&2; exit 2; }
  local encoded
  encoded="$(python3 -c 'import sys, urllib.parse; print(urllib.parse.quote(sys.argv[1], safe=""))' "$package")"
  local endpoint="/orgs/$owner/packages/container/$encoded/versions"
  if ! versions="$(gh api --paginate "$endpoint" 2>/dev/null)"; then
    endpoint="/users/$owner/packages/container/$encoded/versions"
    versions="$(gh api --paginate "$endpoint")"
  fi
  VERSIONS_JSON="$versions" python3 - "$keep" "$keep_tag" "$keep_digest" <<'PYEOF' | while IFS= read -r vid; do
import json, os, sys
keep = int(sys.argv[1])
keep_tag = sys.argv[2]
keep_digest = sys.argv[3]
raw = os.environ.get("VERSIONS_JSON", "").strip()
items = sorted(json.loads(raw) if raw else [], key=lambda x: x["created_at"], reverse=True)
kept = 0
for item in items:
    tags = item.get("metadata", {}).get("container", {}).get("tags", [])
    if keep_digest and item.get("name") == keep_digest:
        kept += 1
        continue
    if keep_tag and keep_tag in tags:
        kept += 1
        continue
    if not tags:
        # Never blindly delete untagged manifests: multi-manifest OCI indexes
        # reference untagged child platform/attestation manifests by digest.
        continue
    if kept < keep:
        kept += 1
        continue
    print(item["id"])
PYEOF
    [ -n "$vid" ] || continue
    echo "Deleting stale GHCR version $vid"
    gh api --method DELETE "$endpoint/$vid" || true
  done
}

cmd="${1:-}"
shift || true
case "$cmd" in
  tag) compute_tag ;;
  ref) image_ref ;;
  changed) changed_variants ;;
  unpack) unpack_pinned "$@" ;;
  stage) stage_rootfs "$@" ;;
  build) build_image "$@" ;;
  prune) prune_ghcr "$@" ;;
  *) echo "usage: oracle-image.sh <tag|ref|changed|unpack|stage|build|prune> ..." >&2; exit 2 ;;
esac
