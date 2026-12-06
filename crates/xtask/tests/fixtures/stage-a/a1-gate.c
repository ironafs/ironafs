/* SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
 * SPDX-License-Identifier: GPL-3.0-or-later
 */

#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <unistd.h>

static int descriptor(const char *text)
{
    char *end;
    errno = 0;
    long fd = strtol(text, &end, 10);
    if (errno != 0 || end == text || *end != '\0' || fd <= STDERR_FILENO || fd > INT_MAX)
        return -1;
    return (int)fd;
}

static int completed(pid_t helper)
{
    int status;
    pid_t done;
    do {
        done = waitpid(helper, &status, 0);
    } while (done < 0 && errno == EINTR);
    return done == helper && WIFEXITED(status) && WEXITSTATUS(status) == 0;
}

static int awaiting_release(int gate)
{
    struct pollfd request = { .fd = gate, .events = POLLIN };
    int count;
    do {
        count = poll(&request, 1, 0);
    } while (count < 0 && errno == EINTR);
    return count == 0;
}

/* Keep our PID live until the privileged helper has used it. */
int main(int argc, char **argv)
{
    if (argc < 6)
        return 125;
    int gate = descriptor(argv[1]);
    int ready = descriptor(argv[2]);
    if (gate < 0 || ready < 0 || gate == ready || !awaiting_release(gate))
        return 125;
    char pid[32];
    int length = snprintf(pid, sizeof pid, "%ld\n", (long)getpid());
    int input[2];
    if (length < 1 || (size_t)length >= sizeof pid || pipe(input) != 0)
        return 125;
    if (write(input[1], pid, (size_t)length) != length || close(input[1]) != 0)
        return 125;

    pid_t helper = fork();
    if (helper < 0)
        return 125;
    if (helper == 0) {
        int sink = open("/dev/null", O_WRONLY);
        if (close(gate) != 0 || close(ready) != 0 || dup2(input[0], STDIN_FILENO) < 0 ||
            (input[0] != STDIN_FILENO && close(input[0]) != 0) || sink < 0 ||
            dup2(sink, STDOUT_FILENO) < 0 || (sink != STDOUT_FILENO && close(sink) != 0))
            _exit(125);
        execl("/usr/bin/sudo", "sudo", "-n", "/usr/bin/timeout", "--foreground", "--signal=KILL", "5s",
              "/usr/bin/tee", "--", argv[3], (char *)NULL);
        _exit(125);
    }
    int closed = close(input[0]);
    if (!completed(helper) || closed != 0 || !awaiting_release(gate))
        return 125;

    /* Check that a fresh sudo invocation stays inside the owning group. */
    helper = fork();
    if (helper < 0)
        return 125;
    if (helper == 0) {
        int input_null = open("/dev/null", O_RDONLY);
        if (close(gate) != 0 || close(ready) != 0 || input_null < 0 ||
            dup2(input_null, STDIN_FILENO) < 0 ||
            (input_null != STDIN_FILENO && close(input_null) != 0))
            _exit(125);
        execl("/usr/bin/sudo", "sudo", "-n", "/usr/bin/timeout", "--foreground", "--signal=KILL", "5s",
              "/bin/sh", "-c", "IFS= read -r group < /proc/self/cgroup || exit 1; "
              "case \"$group\" in \"$1\") exit 0;; *) exit 1;; esac",
              "sh", argv[4], (char *)NULL);
        _exit(125);
    }
    if (!completed(helper) || write(ready, "1", 1) != 1 || close(ready) != 0)
        return 125;

    char release;
    ssize_t received;
    do {
        received = read(gate, &release, 1);
    } while (received < 0 && errno == EINTR);
    if (close(gate) != 0 || received != 1 || release != '1')
        return 125;

    execvp(argv[5], &argv[5]);
    return 125;
}
