#!/usr/bin/env bash
set -euo pipefail

bash "$(dirname "$0")/gen-fixtures"

if [ "$#" -eq 0 ]; then
  exec cargo nextest run --workspace
fi

exec cargo nextest run "$@"
