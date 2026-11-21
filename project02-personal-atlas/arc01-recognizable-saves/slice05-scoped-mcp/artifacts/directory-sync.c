#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <sys/stat.h>
#include <unistd.h>

static int test_fcntl(int fd, int command, ...) {
    if (command == F_FULLFSYNC) {
        struct stat entry;
        if (fstat(fd, &entry) == 0 && S_ISDIR(entry.st_mode)) {
            (void)write(STDERR_FILENO, "injected directory sync failure\n", 32);
            errno = EIO;
            return -1;
        }
        return fcntl(fd, command);
    }

    va_list arguments;
    va_start(arguments, command);
    int result;
    switch (command) {
        case F_DUPFD:
        case F_DUPFD_CLOEXEC:
        case F_SETFD:
        case F_SETFL:
            result = fcntl(fd, command, va_arg(arguments, int));
            break;
        case F_GETLK:
        case F_SETLK:
        case F_SETLKW:
        case F_GETPATH:
            result = fcntl(fd, command, va_arg(arguments, void *));
            break;
        default:
            result = fcntl(fd, command);
    }
    va_end(arguments);
    return result;
}

__attribute__((used, section("__DATA,__interpose")))
static const struct {
    const void *replacement;
    const void *replacee;
} substitute = { (const void *)test_fcntl, (const void *)fcntl };
