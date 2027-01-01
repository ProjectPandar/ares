#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# shellcheck source=scripts/ci/toolchain-image.env
source "${ROOT}/scripts/ci/toolchain-image.env"

bin_dir="${1:-}"
if [ -z "${bin_dir}" ]; then
  if [ -n "${RUNNER_TEMP:-}" ]; then bin_dir="${RUNNER_TEMP}/ares-wasm-opt/bin"; else bin_dir="${HOME}/.cache/ares-wasm-opt/bin"; fi
fi
mkdir -p "${bin_dir}"
work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
url="https://github.com/WebAssembly/binaryen/releases/download/version_${WASM_OPT_VERSION}/binaryen-version_${WASM_OPT_VERSION}-x86_64-linux.tar.gz"
curl -fsSL "${url}" -o "${work}/binaryen.tar.gz"
printf '%s  %s\n' "${WASM_OPT_SHA256}" "${work}/binaryen.tar.gz" | sha256sum -c -
tar -xzf "${work}/binaryen.tar.gz" -C "${bin_dir}" --strip-components=2 "binaryen-version_${WASM_OPT_VERSION}/bin/wasm-opt"
chmod 755 "${bin_dir}/wasm-opt"
"${bin_dir}/wasm-opt" --version
if [ -n "${GITHUB_PATH:-}" ]; then
  echo "${bin_dir}" >> "${GITHUB_PATH}"
fi
