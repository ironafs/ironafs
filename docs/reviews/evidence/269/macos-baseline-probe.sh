#!/bin/sh
# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later

PATH=/usr/bin:/bin:/usr/sbin:/sbin
LC_ALL=C
export PATH LC_ALL
unset CLICOLOR CLICOLOR_FORCE LSCOLORS
umask 077

nl='
'
tab=$(printf '\t')

die() {
    printf 'error=%s\n' "$1"
    exit 1
}

# Redact literal strings before printing. Match the most specific path first.
redact_user() {
    while case $1 in *"$run_name"*) true ;; *) false ;; esac; do
        printf '%s<user>' "${1%%"$run_name"*}"
        set -- "${1#*"$run_name"}"
    done
    printf '%s' "$1"
}

redact_home() {
    while case $1 in *"$HOME"*) true ;; *) false ;; esac; do
        redact_user "${1%%"$HOME"*}"
        printf '%s' '<home>'
        set -- "${1#*"$HOME"}"
    done
    redact_user "$1"
}

redact() {
    while case $1 in *"$fixture"*) true ;; *) false ;; esac; do
        redact_home "${1%%"$fixture"*}"
        printf '%s' '<fixture>'
        set -- "${1#*"$fixture"}"
    done
    redact_home "$1"
}

emit() {
    printf '%s=' "$1"
    shift
    while case $1 in *"$nl"*) true ;; *) false ;; esac; do
        redact "${1%%"$nl"*}"
        printf '%s' '\n'
        set -- "${1#*"$nl"}"
    done
    redact "$1"
    printf '\n'
}

absolute_path() {
    case $1 in
        /*) set -- "$1" ;;
        *)
            # Preserve control bytes at the end of the working directory name.
            path_prefix=$(pwd -P && printf '.') || return 1
            set -- "${path_prefix%"$nl."}/$1"
            ;;
    esac
    while [ "$1" != / ] && [ "${1%/}" != "$1" ]; do
        set -- "${1%/}"
    done
    case $1 in
        *[[:cntrl:]]*|*//*|*/./*|*/../*|*/.|*/..) return 1 ;;
    esac
    printf '%s\n' "$1"
}

[ "$#" -eq 2 ] && [ -n "$1" ] && [ -n "$2" ] ||
    die 'usage: measure-macos-host.sh TARGET NEW_OR_EMPTY_FIXTURE_DIR'
case ${HOME-} in ''|/) die 'HOME must identify the run account home' ;; esac
HOME=$(absolute_path "$HOME") || die 'invalid HOME'
target=$(absolute_path "$1") || die 'invalid target path'
fixture=$(absolute_path "$2") || die 'invalid fixture path'
[ "$fixture" != / ] || die 'invalid fixture path'
run_uid=$(/usr/bin/id -u) || die '/usr/bin/id -u'
run_name=$(/usr/bin/id -un) || die '/usr/bin/id -un'
[ -n "$run_name" ] || die 'empty run account name'

product=$(/usr/bin/sw_vers -productVersion) || die '/usr/bin/sw_vers -productVersion'
build=$(/usr/bin/sw_vers -buildVersion) || die '/usr/bin/sw_vers -buildVersion'
arch=$(/usr/bin/uname -m) || die '/usr/bin/uname -m'
mounts=$(/sbin/mount) || die '/sbin/mount'
emit venue.product_version "$product"
emit venue.build "$build"
emit venue.arch "$arch"
emit venue.run_uid "$run_uid"
emit venue.run_user "$run_name"

failed=0
record_error() {
    emit "$key.error" "$1"
    failed=1
}

filesystem() {
    # df follows the final symlink. Query its parent to measure the link's mount.
    fs_path=$path
    if [ "$is_link" = yes ]; then
        fs_path=${path%/*}
        fs_path=${fs_path:-/}
    fi
    df_output=$(/bin/df -P "$fs_path" 2>/dev/null) || {
        record_error '/bin/df -P'
        return
    }
    IFS=' ' read -r source blocks used available capacity mountpoint <<DF
${df_output#*"$nl"}
DF
    [ -n "$mountpoint" ] || {
        record_error 'unrecognised df row'
        return
    }
    prefix="$source on $mountpoint ("
    while IFS= read -r mount_line; do
        case $mount_line in
            "$prefix"*')')
                options=${mount_line#"$prefix"}
                options=${options%')'}
                emit "$key.mountpoint" "$mountpoint"
                emit "$key.fs_type" "${options%%,*}"
                flags=${options#*, }
                [ "$flags" != "$options" ] || flags=
                emit "$key.mount_flags" "$flags"
                return
                ;;
        esac
    done <<MOUNTS
$mounts
MOUNTS
    record_error 'df mount missing from /sbin/mount'
}

acl_entry() {
    case $1 in
        *[[:cntrl:]]*) return 1 ;;
        *': '*) ;;
        *) return 1 ;;
    esac
    acl_index=${1%%:*}
    acl_index=${acl_index# }
    case $acl_index in ''|*[!0-9]*) return 1 ;; esac
    set -- "${1#*: }"
    case $1 in ' '*|*'  '*) return 1 ;; esac
    acl_subject=${1%% *}
    [ -n "$acl_subject" ] || return 1
    case $1 in
        "$acl_subject allow "*|"$acl_subject deny "*) ;;
        *) return 1 ;;
    esac
    set -- "${1#* }"
    case ${1#* } in
        ''|,*|*,|*,,*|*[!a-z_,]*) return 1 ;;
    esac
}

list_acl() {
    acl_count=0
    listing_ok=yes
    if ! listing=$(/bin/ls -ldenq -- "$path" 2>&1); then
        listing_ok=no
        record_error '/bin/ls -ldenq'
    fi
    header=no
    while IFS= read -r line; do
        if [ "$header" = no ]; then
            case $line in
                [bcdlps-][r-][w-][xsS-][r-][w-][xsS-][r-][w-][xtT-]' '*|\
                [bcdlps-][r-][w-][xsS-][r-][w-][xsS-][r-][w-][xtT-][+@]' '*)
                    emit "$key.ls_header" "$line"
                    header=yes
                    continue ;;
            esac
        elif acl_entry "$line"; then
            emit "$key.acl.$acl_index" "$line"
            acl_count=$((acl_count + 1))
            continue
        fi
        emit unrecognised "$line"
        listing_ok=no
        failed=1
    done <<LISTING
$listing
LISTING
    emit "$key.acl_count" "$acl_count"
}

inspect() {
    key=$1
    path=$2
    emit "$key.path" "$path"
    is_link=no
    link_target=
    if [ -L "$path" ]; then
        is_link=yes
        if link_target=$(/usr/bin/readlink -n "$path" 2>/dev/null && printf '.'); then
            link_target=${link_target%.}
        else
            record_error '/usr/bin/readlink'
        fi
    fi
    emit "$key.symlink" "$is_link"
    emit "$key.readlink" "$link_target"

    owner_uid= mode= kind=
    # %OMp is the special-bit digit; %03OLp is the three access digits.
    if metadata=$(/usr/bin/stat -f "%u${tab}%Su${tab}%g${tab}%Sg${tab}%OMp%03OLp${tab}%HT" "$path" 2>/dev/null); then
        IFS=$tab read -r owner_uid owner_name group_gid group_name mode kind <<META
$metadata
META
        emit "$key.owner_uid" "$owner_uid"
        emit "$key.owner_name" "$owner_name"
        emit "$key.group_gid" "$group_gid"
        emit "$key.group_name" "$group_name"
        emit "$key.mode_octal" "$mode"
        emit "$key.type" "$kind"
        filesystem
    else
        record_error '/usr/bin/stat -f'
    fi
    list_acl

    # xattr's short form reports names directly without accessing values.
    if attrs=$(/usr/bin/xattr -s "$path" 2>/dev/null); then
        attr_count=0
        if [ -n "$attrs" ]; then
            while IFS= read -r attr; do
                attr_count=$((attr_count + 1))
                emit "$key.xattr.$attr_count" "$attr"
            done <<ATTRS
$attrs
ATTRS
        fi
        emit "$key.xattr_count" "$attr_count"
    else
        record_error '/usr/bin/xattr -s'
    fi
}

seen=$nl
path_count=0
walk() {
    set -- "$1"
    while :; do
        case $seen in
            *"$nl$1$nl"*) ;;
            *)
                path_count=$((path_count + 1))
                inspect "path.$path_count" "$1"
                seen=$seen$1$nl
                ;;
        esac
        [ "$1" != / ] || break
        set -- "${1%/*}"
        set -- "${1:-/}"
    done
}

for named_path in / /var /private/var /tmp /private/tmp /Users "$HOME" "$target"; do
    walk "$named_path"
done

for alias in var tmp etc; do
    walk "/$alias"
    emit "alias.$alias.expected" "/private/$alias"
    if resolved=$(CDPATH= cd -P "/$alias" 2>/dev/null && pwd -P); then
        emit "alias.$alias.resolved" "$resolved"
        walk "$resolved"
    else
        emit "alias.$alias.error" 'cd -P'
        failed=1
    fi
done

fixture_root=$fixture
if [ -e "$fixture" ] || [ -L "$fixture" ]; then
    [ ! -L "$fixture" ] && [ -d "$fixture" ] && [ -r "$fixture" ] &&
        [ -x "$fixture" ] && [ "$(/usr/bin/stat -f '%u' "$fixture")" = "$run_uid" ] ||
        die 'fixture directory must be accessible and owned by the run account'
    for entry in "$fixture"/* "$fixture"/.[!.]* "$fixture"/..?*; do
        if [ -e "$entry" ] || [ -L "$entry" ]; then
            die 'fixture directory must be empty'
        fi
    done
    fixture_root=$fixture/cases
fi
/bin/mkdir -m 700 "$fixture_root" 2>/dev/null || die '/bin/mkdir -m 700 <fixture>'

dirs='positive group_writable other_writable special_1700 special_2700 special_4700 deny deny_inherit allow two_entries'
cleanup() {
    status=$?
    trap - 0 HUP INT TERM
    for leaf in link dangling; do
        /bin/rm -f "$fixture_root/$leaf" 2>/dev/null || status=1
    done
    for leaf in $dirs; do
        clean_dir=$fixture_root/$leaf
        if [ -d "$clean_dir" ] && [ ! -L "$clean_dir" ]; then
            /bin/chmod -N "$clean_dir" 2>/dev/null || status=1
            /bin/rmdir "$clean_dir" 2>/dev/null || status=1
        fi
    done
    if /bin/rmdir "$fixture_root" 2>/dev/null; then
        emit fixture.cleanup removed
    else
        emit fixture.cleanup '/bin/rmdir failed'
        status=1
    fi
    exit "$status"
}
trap 'cleanup' 0
trap 'exit 1' HUP INT TERM

/bin/chmod -N "$fixture_root" 2>/dev/null || die '/bin/chmod -N <fixture>'
for leaf in $dirs; do
    /bin/mkdir -m 700 "$fixture_root/$leaf" 2>/dev/null ||
        die "/bin/mkdir fixture $leaf"
done
/bin/chmod 0720 "$fixture_root/group_writable" || die '/bin/chmod group_writable'
/bin/chmod 0702 "$fixture_root/other_writable" || die '/bin/chmod other_writable'
for special_mode in 1700 2700 4700; do
    /bin/chmod "$special_mode" "$fixture_root/special_$special_mode" ||
        die "/bin/chmod fixture special_$special_mode"
done
/bin/chmod +a 'everyone deny delete' "$fixture_root/deny" || die '/bin/chmod +a deny'
/bin/chmod +a 'everyone deny delete,file_inherit,directory_inherit' "$fixture_root/deny_inherit" ||
    die '/bin/chmod +a deny_inherit'
/bin/chmod +a "$run_name allow list" "$fixture_root/allow" || die '/bin/chmod +a allow'
/bin/chmod +a 'everyone deny delete' "$fixture_root/two_entries" ||
    die '/bin/chmod +a two_entries deny'
/bin/chmod +a "$run_name allow list" "$fixture_root/two_entries" ||
    die '/bin/chmod +a two_entries allow'
/bin/ln -s positive "$fixture_root/link" || die '/bin/ln -s link'
/bin/ln -s missing "$fixture_root/dangling" || die '/bin/ln -s dangling'

for leaf in $dirs link dangling; do
    inspect "fixture.$leaf" "$fixture_root/$leaf"
    case $leaf in
        special_*)
            if [ "$mode" != "${leaf#special_}" ] || [ "$owner_uid" != "$run_uid" ] ||
                [ "$is_link" != no ] || [ "$kind" != Directory ] || [ "$listing_ok" != yes ] ||
                [ "$acl_count" -ne 0 ]; then
                record_error 'expected a run-owned ACL-free directory with the requested special mode'
                emit "$key.strict" unmeasured
                continue
            fi
            ;;
    esac
    verdict=refuse
    case $mode in
        [0-7][0-7][0-7][0-7])
            if [ "$is_link" = no ] && [ "$kind" = Directory ] &&
                [ "$owner_uid" = "$run_uid" ] && [ "$listing_ok" = yes ] &&
                [ "$acl_count" -eq 0 ] && [ $((0$mode & 07022)) -eq 0 ]; then
                verdict=accept
            fi
            ;;
        *) verdict=refuse ;;
    esac
    emit "$key.strict" "$verdict"
    case "$leaf:$verdict" in positive:accept) ;; positive:*|*:accept) failed=1 ;; esac
done
exit "$failed"
