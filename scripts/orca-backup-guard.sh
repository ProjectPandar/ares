# Sourced by both launchers: builds orca-backup-guard.c and names the library in `backup_guard`.
scripts="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
backup_guard="$scripts/../target/orca-backup-guard.so"
if [ ! "$backup_guard" -nt "$scripts/orca-backup-guard.c" ]; then
    mkdir -p "$scripts/../target"
    # Without the C library: the library is loaded beside the one of the reference program.
    cc -shared -fPIC -O2 -nostdlib -o "$backup_guard.$$" "$scripts/orca-backup-guard.c"
    mv -f "$backup_guard.$$" "$backup_guard"
fi
