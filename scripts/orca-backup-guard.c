/* Preloaded into the original by both launchers, because it can abort by itself at the end of a run.
 *
 * With two input files the destructor of a temporary model leaves a task for the backup thread: delete `3D/Objects` of
 * the backup folder and create it again (`bbs_3mf.cpp:9474-9483`). The main thread deletes the whole folder
 * (`Model.cpp:1147-1158`). When `Objects` comes back between its two steps, the deletion of `3D` fails and nothing
 * catches the exception. The folder that came back is deleted here, as if the task had been done first.
 */
#include <errno.h>
#include <fcntl.h>
#include <string.h>
#include <sys/syscall.h>
#include <unistd.h>

int unlinkat(int parent, const char *name, int flags)
{
    while (syscall(SYS_unlinkat, parent, name, flags) != 0) {
        if (errno != ENOTEMPTY || strcmp(name, "3D") != 0)
            return -1;
        if (syscall(SYS_unlinkat, parent, "3D/Objects", AT_REMOVEDIR) != 0) {
            errno = ENOTEMPTY;
            return -1;
        }
    }
    return 0;
}
