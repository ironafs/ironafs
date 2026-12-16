# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Admit only the selected synthetic home or socket control."""

from contextlib import contextmanager
from pathlib import Path
import socket
from threading import Event, Thread
from time import monotonic

from fixtures import small_regular_file
from miri_records import MiriError

CHALLENGE = b"ironafs-stage-a-miri\n"


def input_path(selected, home):
    argument = Path(selected["argument"])
    return home / argument if selected["selector"] == "home-relative" else argument


def require_absent(path):
    if path.parent.exists() or path.parent.is_symlink():
        raise MiriError("synthetic prerequisite input path is occupied")


@contextmanager
def admitted_input(selected, present, marker, home, *, require_reply=False):
    path = input_path(selected, home)
    require_absent(path)
    if not present:
        yield
        return

    path.parent.mkdir(mode=0o700)
    try:
        if selected["selector"] == "home-relative":
            with path.open("xb") as output:
                output.write(marker)
            if small_regular_file(path, 80) != marker:
                raise MiriError("admitted home input differs from its marker")
            yield
            return
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as listener:
            listener.bind(str(path))
            listener.listen(1)
            listener.settimeout(0.1)
            stopping, exchanged = Event(), Event()

            def answer():
                while not stopping.is_set():
                    try:
                        connection, _ = listener.accept()
                    except TimeoutError:
                        continue
                    except OSError:
                        return
                    with connection:
                        try:
                            challenge = bytearray()
                            deadline = monotonic() + 2
                            while len(challenge) < len(CHALLENGE):
                                remaining = deadline - monotonic()
                                if remaining <= 0:
                                    return
                                connection.settimeout(remaining)
                                chunk = connection.recv(len(CHALLENGE) - len(challenge))
                                if not chunk:
                                    return
                                challenge.extend(chunk)
                            if challenge == CHALLENGE:
                                connection.sendall(marker)
                                exchanged.set()
                        except OSError:
                            return
                    return

            thread = Thread(target=answer)
            thread.start()
            try:
                yield
            finally:
                stopping.set()
                thread.join()
            if require_reply and not exchanged.is_set():
                raise MiriError("native socket control lacks the inert challenge exchange")
    finally:
        if path.parent.is_symlink():
            raise MiriError("synthetic prerequisite parent changed during cleanup")
        path.unlink(missing_ok=True)
        path.parent.rmdir()
