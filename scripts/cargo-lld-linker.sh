#!/usr/bin/env bash
if [ -n "${ARES_RUSTC_LLD_DIR:-}" ] && [ -x "${ARES_RUSTC_LLD_DIR}/ld.lld" ]; then
    exec cc -fuse-ld=lld -B"${ARES_RUSTC_LLD_DIR}" "$@"
fi
sysroot="$(rustc --print sysroot 2>/dev/null || true)"
lld_dir="${sysroot}/lib/rustlib/x86_64-unknown-linux-gnu/bin/gcc-ld"
if [ -n "${sysroot}" ] && [ -x "${lld_dir}/ld.lld" ]; then
    exec cc -fuse-ld=lld -B"${lld_dir}" "$@"
fi
exec cc "$@"
