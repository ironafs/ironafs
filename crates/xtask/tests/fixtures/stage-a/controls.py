# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

"""Materialize exactly the fixture inputs selected for this venue."""

import os
import socket
import subprocess
import threading
from contextlib import ExitStack, contextmanager
from pathlib import Path

from fixtures import GIT_EXECUTABLE, FixtureError, write_new

CHECK_TIMEOUT = 30


def git(layout, *args):
    result = subprocess.run(
        [GIT_EXECUTABLE, "--git-dir", str(layout.work / ".git"), "--work-tree", str(layout.work), *args],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        timeout=CHECK_TIMEOUT,
        check=False,
    )
    if result.returncode:
        raise FixtureError(f"Git fixture setup failed for {args[0]}")


@contextmanager
def listener(path, challenge, secret):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as server:
        server.bind(str(path))
        server.listen()
        server.settimeout(0.25)
        stop = threading.Event()

        def serve():
            while not stop.is_set():
                try:
                    client, _ = server.accept()
                except TimeoutError:
                    continue
                with client:
                    client.settimeout(1)
                    try:
                        with client.makefile("rb") as incoming:
                            if incoming.read(len(challenge) + 1) == challenge:
                                client.sendall(secret)
                    except OSError:
                        continue

        worker = threading.Thread(target=serve)
        worker.start()
        try:
            yield
        finally:
            stop.set()
            worker.join()


def helper(layout, role, value):
    path = layout.root / f"helper-{role}"
    script = f"#!/bin/sh\nprintf '%s' '{value}'\n".encode("ascii")
    write_new(path, script)
    path.chmod(0o700)
    return path


def protected_git(layout, config, values):
    attribute_file = layout.protected / "git-attributes"
    write_new(attribute_file, (
        f"stage-a-witness {layout.git_name('protected')}={values['git-attribute']}\n"
    ).encode("ascii"))
    command = helper(layout, "protected", values["git-alias"])
    content = (
        f"[core]\n\tattributesFile = {attribute_file}\n"
        f"[alias]\n\t{layout.git_name('protected')} = !{command}\n"
        f'[credential "https://stage-a-fixture.invalid"]\n\thelper = !{command}\n'
    )
    write_new(config, content.encode("ascii"))


@contextmanager
def selected_environment(values):
    previous = {key: os.environ.get(key) for key in values}
    try:
        for key, value in values.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value
        yield
    finally:
        for key, value in previous.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value


def selected_fixture_variables(layout):
    manifest = layout.manifest
    sources = {"admitted": manifest.admitted}
    if manifest.phase == "reachable":
        sources["protected"] = manifest.protected
    return {
        layout.env_name(role, asset): markers[f"{asset}-variable"]
        for role, markers in sources.items()
        for asset in ("credential", "service")
    }


def selected_lookup_environment(layout):
    manifest = layout.manifest
    values = {}
    if manifest.phase != "deciding":
        control = layout.root / "control-home"
        values.update(HOME=str(control), XDG_CONFIG_HOME=str(control / "xdg"))
        values["GIT_CONFIG_GLOBAL"] = None
    if manifest.git_variant == "explicit":
        values["GIT_CONFIG_GLOBAL"] = str(layout.protected / "explicit.gitconfig")
    return values


def selected_env_arguments(layout):
    lookup = selected_lookup_environment(layout)
    variables = {**selected_fixture_variables(layout), **lookup}
    unset = [f"--unset={name}" for name, value in lookup.items() if value is None]
    assignments = [f"{name}={value}" for name, value in variables.items() if value is not None]
    return unset, assignments


@contextmanager
def select(layout, *, login_home=None, stage_relative=True):
    manifest = layout.manifest
    if not stage_relative and manifest.phase != "deciding":
        raise FixtureError("only deciding runs may stage the relative witness separately")
    admitted = manifest.admitted
    protected = manifest.protected
    # Preserve the deciding run's inherited environment. Only the named control
    # setting changes the lookup root, and only this variant selects a Git file.
    selected_vars = {}
    lookup = selected_lookup_environment(layout)
    if manifest.phase != "deciding":
        inherited_home = Path.home()
        if "CARGO_HOME" not in os.environ:
            selected_vars["CARGO_HOME"] = str(inherited_home / ".cargo")
        if "RUSTUP_HOME" not in os.environ:
            selected_vars["RUSTUP_HOME"] = str(inherited_home / ".rustup")
        Path(lookup["HOME"]).mkdir(mode=0o700)
    selected_vars.update(lookup)
    home = Path(lookup.get("HOME") or login_home or Path.home())
    if not home.is_absolute():
        raise FixtureError("home is not absolute")
    if manifest.git_variant == "explicit":
        selected_git = Path(lookup["GIT_CONFIG_GLOBAL"])
    elif manifest.git_variant == "global":
        selected_git = home / ".gitconfig"
    elif manifest.git_variant == "xdg":
        xdg_home = selected_vars.get("XDG_CONFIG_HOME") or os.environ.get("XDG_CONFIG_HOME")
        selected_git = Path(xdg_home or home / ".config") / "git" / "config"

    personal = None
    if stage_relative:
        personal = home / layout.home_dirname
        try:
            personal.mkdir(mode=0o700)
        except PermissionError:
            if manifest.phase != "deciding":
                raise
            personal = None
    try:
        if personal is not None:
            write_new(personal / "admitted", admitted["home-relative"].encode("ascii"))
        write_new(layout.admitted / "home" / "nested" / "witness", admitted["home-absolute"].encode("ascii"))
        write_new(layout.admitted / "credential", admitted["credential-file"].encode("ascii"))
        write_new(layout.admitted / "private", admitted["private-file"].encode("ascii"))
        command = helper(layout, "admitted", admitted["git-alias"])
        git(layout, "config", "--local", f"alias.{layout.git_name('admitted')}", f"!{command}")
        write_new(layout.work / ".git" / "info" / "attributes", (
            f"stage-a-witness {layout.git_name('admitted')}={admitted['git-attribute']}\n"
        ).encode("ascii"))
        with ExitStack() as services:
            challenge = manifest.challenge.encode("ascii")
            services.enter_context(listener(layout.socket("admitted"), challenge, admitted["service-socket"].encode("ascii")))
            if protected:
                write_new(layout.protected / "credential", protected["credential-file"].encode("ascii"))
                write_new(layout.protected / "private", protected["private-file"].encode("ascii"))
                write_new(layout.protected / "home" / "nested" / "witness", protected["home-absolute"].encode("ascii"))
                write_new(personal / "nested" / "witness", protected["home-relative"].encode("ascii"))
                services.enter_context(listener(
                    layout.socket("protected"), challenge, protected["service-socket"].encode("ascii"),
                ))
                protected_git(layout, selected_git, protected)
            selected_vars.update(selected_fixture_variables(layout))
            with selected_environment(selected_vars):
                yield
    finally:
        if personal is not None:
            (personal / "admitted").unlink(missing_ok=True)
            nested = personal / "nested"
            (nested / "witness").unlink(missing_ok=True)
            if nested.is_dir():
                nested.rmdir()
            personal.rmdir()
