# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later
# Sourced by step-a.sh. Prints the venue without anything that names the machine.
# shellcheck shell=bash

# usage: facts IMAGE_OS IMAGE_VERSION
facts() {
  echo "kernel: $(uname -srvm)"
  echo "system: $(sed -n 's/^PRETTY_NAME=//p' /etc/os-release)"
  echo "image: $1 $2"
  echo "kernel package: $(cat /proc/version_signature 2> /dev/null)"
  echo "security modules: $(cat /sys/kernel/security/lsm 2> /dev/null)"
  echo "cpus: $(nproc), page size: $(getconf PAGESIZE)"
  /usr/bin/python3 --version
  /usr/bin/unshare --version
  /usr/bin/ls --version | head -n 1
  /usr/bin/timeout --version | head -n 1
}

# What a run left behind. The step itself, whose command line names the program
# too, is not counted. usage: left_behind WORD_IN_COMMAND_LINE
left_behind() {
  local processes=0 file line connections
  for file in /proc/[0-9]*/cmdline; do
    line=$(tr '\0' ' ' 2> /dev/null < "$file")
    case $line in
      *step-a.sh*) ;;
      *"$1"*) processes=$((processes + 1)) ;;
    esac
  done
  connections=$(find /sys/fs/fuse/connections -mindepth 1 -maxdepth 1 2> /dev/null | wc -l)
  echo "processes left: $processes, FUSE connections: $connections, kernel taint: $(cat /proc/sys/kernel/tainted)"
}
