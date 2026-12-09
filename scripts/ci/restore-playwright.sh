#!/usr/bin/env bash
set -euo pipefail

image="${1:?usage: restore-playwright.sh <image> <destination>}"
destination="${2:?usage: restore-playwright.sh <image> <destination>}"

rm -rf "$destination"
mkdir -p "$destination"
docker pull "$image"
container_id="$(docker create "$image" /nonexistent)"
trap 'docker rm -f "$container_id" >/dev/null 2>&1 || true' EXIT
docker cp "$container_id:/ms-playwright/." "$destination/"
test -n "$(find "$destination" -mindepth 1 -maxdepth 1 -print -quit)"
