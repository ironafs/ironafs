// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

/*
 * Helper for hosted fault plant H5: leaves a zombie thread-group leader
 * with one live worker thread holding the inner mount namespace.
 */

#include <pthread.h>
#include <unistd.h>

static void *hold_namespace(void *unused) {
    (void)unused;
    sleep(25);
    return 0;
}

int main(void) {
    pthread_t worker;
    if (pthread_create(&worker, 0, hold_namespace, 0) != 0) {
        return 1;
    }
    pthread_exit(0);
}
