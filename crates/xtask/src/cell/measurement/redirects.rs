// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded host observations of the pinned snapshot's HTTP routes.

use super::host_tools::{bounded_output, scrubbed, system_tool};
use super::identity::{Field, field_text};
use super::*;

const HEADER_LIMIT: usize = 32 << 10;
const MAX_HOPS: usize = 5;

pub(super) struct Reply<'a> {
    pub(super) status: u16,
    pub(super) location: Option<&'a str>,
    pub(super) length: Option<u64>,
}

pub(super) fn parse_headers(text: &str) -> Field<Reply<'_>> {
    let mut lines = text.lines();
    loop {
        let status_line = lines.next().ok_or("missing")?;
        let mut parts = status_line.split_ascii_whitespace();
        if !matches!(
            parts.next(),
            Some("HTTP/1.0" | "HTTP/1.1" | "HTTP/2" | "HTTP/3")
        ) {
            return Err("malformed");
        }
        let status = parts
            .next()
            .filter(|s| s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|s| s.parse().ok())
            .filter(|status| (100..=599).contains(status))
            .ok_or("malformed")?;
        let mut reply = Reply {
            status,
            location: None,
            length: None,
        };
        loop {
            let line = lines.next().ok_or("malformed")?;
            if line.is_empty() {
                break;
            }
            let (name, value) = line.split_once(':').ok_or("malformed")?;
            let value = value.trim_matches([' ', '\t']);
            if name.eq_ignore_ascii_case("Location") {
                if reply.location.is_some() || !safe_location(value) {
                    return Err("malformed");
                }
                reply.location = Some(value);
            } else if name.eq_ignore_ascii_case("Content-Length") {
                if reply.length.is_some() || !value.bytes().all(|b| b.is_ascii_digit()) {
                    return Err("malformed");
                }
                reply.length = Some(value.parse().map_err(|_| "malformed")?);
            }
        }
        if status >= 200 {
            return if lines.next().is_none() {
                Ok(reply)
            } else {
                Err("malformed")
            };
        }
    }
}

/// Log only public URI characters. Reject user info and ambiguous authority
/// syntax, queries and fragments that could carry credentials.
fn safe_location(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 4096
        && value
            .bytes()
            .all(|b| b.is_ascii_graphic() && !b"\\@?#".contains(&b))
}

fn endpoint(url: &str) -> Field<(&str, &str)> {
    let (scheme, tail) = url.split_once("://").ok_or("malformed")?;
    let authority = tail.split(['/', '?', '#']).next().ok_or("malformed")?;
    if !safe_location(url)
        || scheme.is_empty()
        || !scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
        || authority.is_empty()
        || !authority
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-:".contains(&b))
    {
        return Err("malformed");
    }
    Ok((scheme, authority))
}

pub(super) fn redirect_action(origin: &str, next: &str, followed: usize) -> Field<&'static str> {
    let (scheme, host) = endpoint(next)?;
    Ok(if !scheme.eq_ignore_ascii_case("https") {
        "scheme_change"
    } else if !host.eq_ignore_ascii_case(origin) {
        "host_change"
    } else if followed >= MAX_HOPS {
        "hop_limit"
    } else {
        "follow"
    })
}

fn request(curl: &Path, url: &str) -> Field<String> {
    let mut command = scrubbed(curl);
    command.args([
        "--disable",
        "--silent",
        "--globoff",
        "--noproxy",
        "*",
        "--max-redirs",
        "0",
        "--proto",
        "=https",
        "--max-time",
        "8",
        "-D",
        "-",
        "-o",
        "/dev/null",
        "--max-filesize",
        "1024",
        "--write-out",
        "\n%{redirect_url}\n",
        "--",
        url,
    ]);
    let (code, bytes) = bounded_output(&mut command, None, HEADER_LIMIT)?;
    // Curl can refuse an oversized body after it has received the headers.
    if bytes.is_empty() || !matches!(code, Some(0 | 28 | 63)) {
        return Err("missing");
    }
    String::from_utf8(bytes).map_err(|_| "malformed")
}

fn exchange(text: &str) -> Field<(Reply<'_>, &str)> {
    let text = text.strip_suffix('\n').ok_or("malformed")?;
    let (headers, next) = text.rsplit_once('\n').ok_or("malformed")?;
    Ok((parse_headers(headers)?, next))
}

fn route(
    output: &mut Evidence,
    class: &str,
    url: Field<String>,
    curl: Option<&Path>,
) -> Result<(), Failure> {
    output.note(
        "redirect_request",
        format_args!(
            "{class} {}",
            field_text(url.as_deref().map_err(|&error| error))
        ),
    )?;
    let mut final_status: Field<u16> = Err("missing");
    let mut final_length: Field<u64> = Err("missing");

    let start = url.and_then(|url| {
        let (scheme, origin) = endpoint(&url)?;
        if scheme != "https" {
            return Err("malformed");
        }
        let origin = origin.to_owned();
        Ok((url, origin, curl.ok_or("missing")?))
    });
    match start {
        Ok((mut url, origin, curl)) => {
            for hop in 0..=MAX_HOPS {
                let response = request(curl, &url);
                let reply = response
                    .as_deref()
                    .map_err(|&error| error)
                    .and_then(exchange);
                let endpoint = endpoint(&url).unwrap_or(("malformed", "malformed"));
                let (scheme, host) = endpoint;
                let (reply, next) = match reply {
                    Ok(reply) => reply,
                    Err(error) => {
                        output.note("redirect_hop", format_args!(
                            "{class} hop={hop} scheme={scheme} host={host} status={error} location={error}"
                        ))?;
                        final_status = Err(error);
                        final_length = Err(error);
                        break;
                    }
                };
                let status = reply.status;
                let location = reply.location.unwrap_or("missing");
                output.note("redirect_hop", format_args!(
                    "{class} hop={hop} scheme={scheme} host={host} status={status} location={location:?}"
                ))?;
                if (200..300).contains(&status) {
                    final_status = Ok(status);
                    final_length = reply.length.ok_or("missing");
                    break;
                }
                if !(300..400).contains(&status) || reply.location.is_none() {
                    break;
                }
                let action = redirect_action(&origin, next, hop);
                let (next_scheme, next_host) =
                    self::endpoint(next).unwrap_or(("malformed", "malformed"));
                output.note(
                    "redirect_target",
                    format_args!(
                        "{class} hop={hop} scheme={next_scheme} host={next_host} action={}",
                        field_text(action)
                    ),
                )?;
                if action != Ok("follow") {
                    break;
                }
                url = next.to_owned();
            }
        }
        Err(error) => {
            output.note(
                "redirect_hop",
                format_args!(
                    "{class} hop=0 scheme={error} host={error} status={error} location={error}"
                ),
            )?;
            final_status = Err(error);
            final_length = Err(error);
        }
    }
    output.note(
        "redirect_final_status",
        format_args!("{class} {}", field_text(final_status)),
    )?;
    output.note(
        "redirect_final_content_length",
        format_args!("{class} {}", field_text(final_length)),
    )
}

type IndexRoute = (&'static str, String, Option<String>);

pub(super) const COMPRESSIONS: [&str; 6] = ["xz", "gz", "bz2", "lzma", "zst", "lz4"];

fn planned_uri(line: &str) -> Option<&str> {
    line.strip_prefix('\'')?
        .split_once("' ")
        .map(|(uri, _)| uri)
}

fn by_hash_setting(release: &str) -> Field<Option<bool>> {
    let mut by_hash = None;
    for (name, value) in release.lines().filter_map(|line| line.split_once(':')) {
        if name.eq_ignore_ascii_case("Acquire-By-Hash") {
            if by_hash.is_some() {
                return Err("malformed");
            }
            by_hash = Some(match value.trim() {
                "yes" => true,
                "no" => false,
                _ => return Err("malformed"),
            });
        }
    }
    Ok(by_hash)
}

pub(super) fn index_routes(
    release: &str,
    root: &str,
    suite: &str,
    directory: &str,
    plan: &str,
) -> Field<IndexRoute> {
    use crate::cell::index::{IndexError, release_entry};

    let by_hash = by_hash_setting(release)?;
    let mut signed = Vec::new();
    let base = format!("{root}/dists/{suite}/{directory}");
    for compression in COMPRESSIONS {
        let path = format!("{directory}/Packages.{compression}");
        match release_entry(release.as_bytes(), suite, &path) {
            Ok((_, digest)) => signed.push((
                compression,
                format!("{base}/Packages.{compression}"),
                digest,
            )),
            Err(IndexError::ReleaseEntry { count: 0, .. }) => {}
            Err(_) => return Err("malformed"),
        }
    }
    let mut requested = plan.lines().filter_map(planned_uri);
    let selected = requested.find_map(|uri| signed.iter().position(|(_, path, _)| path == uri));
    let (compression, canonical, digest) = signed
        .into_iter()
        .nth(selected.unwrap_or(0))
        .ok_or("missing")?;
    let by_hash = by_hash
        .unwrap_or(false)
        .then(|| format!("{base}/by-hash/SHA256/{digest}"));
    Ok((compression, canonical, by_hash))
}

pub(super) fn measure<R: Run>(
    run: &mut Trace<R>,
    def: &Definition,
    arch: Arch,
    builder: &str,
) -> Result<(), Failure> {
    let root = def.snapshot.url();
    let suite = &def.snapshot.suite;
    let directory = format!("{}/binary-{}", def.snapshot.component, arch.debian());
    let ordinary = def
        .packages
        .iter()
        .find(|pin| pin.arch == arch && pin.name == "openafs-client")
        .map(|pin| format!("{root}/{}", pin.filename));
    let curl = system_tool("curl");
    let plan = super::identity::engine_output(
        run,
        exec(
            builder,
            "plan original apt index URIs",
            &["timeout", "5s", "apt-get", "--print-uris", "update"],
        ),
    );
    let plan = plan.as_deref().unwrap_or("");
    let release = run
        .verified_release
        .as_deref()
        .ok_or("missing")
        .and_then(|bytes| {
            let mut hash = sha256::Sha256::new();
            hash.update(bytes);
            if hash.finish() != def.snapshot.release {
                return Err("malformed");
            }
            std::str::from_utf8(bytes).map_err(|_| "malformed")
        });
    let index = release.and_then(|text| index_routes(text, &root, suite, &directory, plan));
    let (canonical, by_hash) = match index {
        Ok((compression, canonical, by_hash)) => {
            let planned = plan
                .lines()
                .filter_map(planned_uri)
                .any(|uri| uri == canonical);
            let basis = if planned {
                "apt_print_uris"
            } else {
                "signed_compression_preference"
            };
            let advertised = match release.and_then(by_hash_setting) {
                Ok(Some(true)) => "yes",
                Ok(Some(false)) => "no",
                Ok(None) => "missing",
                Err(error) => error,
            };
            run.note(
                "redirect_index_selection",
                format_args!(
                    "arch={} compression={compression} basis={basis} acquire_by_hash={advertised}",
                    arch.debian()
                ),
            )?;
            (Ok(canonical), by_hash.ok_or("missing"))
        }
        Err(error) => {
            run.note("redirect_index_selection", error)?;
            (Err(error), Err(error))
        }
    };
    run.note(
        "redirect_curl_path",
        curl.as_ref()
            .map_or_else(|| "missing".into(), |path| path.to_string_lossy()),
    )?;
    for (class, url) in [
        ("ca", Ok(format!("{root}/{}", def.ca.filename))),
        ("release", Ok(format!("{root}/dists/{suite}/InRelease"))),
        ("packages_compressed", canonical),
        ("packages_by_hash", by_hash),
        ("pool", ordinary.ok_or("missing")),
    ] {
        route(&mut run.output, class, url, curl.as_deref())?;
    }
    Ok(())
}
