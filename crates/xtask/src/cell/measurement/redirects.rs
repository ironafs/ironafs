// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded host observations of the pinned snapshot's HTTP routes.

use super::host_tools::{bounded_output, scrubbed, system_tool};
use super::identity::{Field, field_text};
use super::quota_evidence::signed_package_indexes;
use super::*;

const HEADER_LIMIT: usize = 32 << 10;
const MAX_HOPS: usize = 5;
const REDIRECT_URL_TAG: &str = "redirect-url=";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Refusal {
    status: &'static str,
    reason: &'static str,
    curl_exit: Option<i32>,
}

type RedirectResult<T> = Result<T, Refusal>;

impl Refusal {
    const fn new(status: &'static str, reason: &'static str) -> Self {
        Self {
            status,
            reason,
            curl_exit: None,
        }
    }

    const fn malformed(reason: &'static str) -> Self {
        Self::new("malformed", reason)
    }

    const fn missing(reason: &'static str) -> Self {
        Self::new("missing", reason)
    }

    const fn with_exit(self, curl_exit: Option<i32>) -> Self {
        Self { curl_exit, ..self }
    }
}

pub(super) struct Reply<'a> {
    pub(super) status: u16,
    pub(super) location: Option<&'a str>,
    pub(super) length: Option<u64>,
}

pub(super) fn parse_headers(text: &str) -> RedirectResult<Reply<'_>> {
    let mut lines = text.lines();
    loop {
        let status_line = lines
            .next()
            .ok_or(Refusal::missing("missing_status_line"))?;
        let mut parts = status_line.split_ascii_whitespace();
        if !matches!(
            parts.next(),
            Some("HTTP/1.0" | "HTTP/1.1" | "HTTP/2" | "HTTP/3")
        ) {
            return Err(Refusal::malformed("unsupported_http_version"));
        }
        let status = parts
            .next()
            .filter(|s| s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|s| s.parse().ok())
            .filter(|status| (100..=599).contains(status))
            .ok_or(Refusal::malformed("invalid_status_code"))?;
        let mut reply = Reply {
            status,
            location: None,
            length: None,
        };
        loop {
            let line = lines
                .next()
                .ok_or(Refusal::malformed("unterminated_header_block"))?;
            if line.is_empty() {
                break;
            }
            let (name, value) = line
                .split_once(':')
                .ok_or(Refusal::malformed("invalid_header_line"))?;
            let value = value.trim_matches([' ', '\t']);
            if name.eq_ignore_ascii_case("Location") {
                if reply.location.is_some() {
                    return Err(Refusal::malformed("duplicate_location"));
                }
                if !safe_location(value) {
                    return Err(Refusal::malformed("invalid_location"));
                }
                reply.location = Some(value);
            } else if name.eq_ignore_ascii_case("Content-Length") {
                if reply.length.is_some() {
                    return Err(Refusal::malformed("duplicate_content_length"));
                }
                if !value.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(Refusal::malformed("invalid_content_length"));
                }
                reply.length = Some(
                    value
                        .parse()
                        .map_err(|_| Refusal::malformed("invalid_content_length"))?,
                );
            }
        }
        if status >= 200 {
            let Some(trailing) = lines.next() else {
                return Ok(reply);
            };
            let reason = if status_line.eq_ignore_ascii_case("HTTP/1.1 200 Connection established")
                || status_line.eq_ignore_ascii_case("HTTP/1.0 200 Connection established")
            {
                "unexpected_proxy_connect"
            } else if trailing.starts_with("HTTP/") {
                "unexpected_extra_header_block"
            } else {
                "unexpected_data_after_headers"
            };
            return Err(Refusal::malformed(reason));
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

fn request(curl: &Path, url: &str) -> RedirectResult<(Option<i32>, String)> {
    let mut command = scrubbed(curl);
    let write_out = format!("\n{REDIRECT_URL_TAG}%{{redirect_url}}\n");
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
        &write_out,
        "--",
        url,
    ]);
    decode_capture(bounded_output(
        &mut command,
        None,
        HEADER_LIMIT + REDIRECT_URL_TAG.len(),
    ))
}

fn decode_capture(
    capture: Result<(Option<i32>, Vec<u8>), &'static str>,
) -> RedirectResult<(Option<i32>, String)> {
    let (code, bytes) = capture.map_err(|error| match error {
        "malformed" => Refusal::malformed("header_output_limit"),
        _ => Refusal::missing("curl_run_failed"),
    })?;
    // Curl can refuse an oversized body after it has received the headers.
    if bytes.is_empty() {
        return Err(Refusal::missing("curl_no_output").with_exit(code));
    }
    if !matches!(code, Some(0 | 28 | 63)) {
        return Err(Refusal::missing("curl_unexpected_exit").with_exit(code));
    }
    String::from_utf8(bytes)
        .map(|text| (code, text))
        .map_err(|_| Refusal::malformed("invalid_header_utf8").with_exit(code))
}

fn parse_capture(text: &str, code: Option<i32>) -> RedirectResult<(Reply<'_>, &str)> {
    let invalid = |reason| Refusal::malformed(reason).with_exit(code);
    let text = text
        .strip_suffix('\n')
        .ok_or_else(|| invalid("unterminated_write_out"))?;
    let (headers, next) = text
        .rsplit_once('\n')
        .ok_or_else(|| invalid("missing_write_out_marker"))?;
    let next = next
        .strip_prefix(REDIRECT_URL_TAG)
        .ok_or_else(|| invalid("missing_write_out_marker"))?;
    Ok((
        parse_headers(headers).map_err(|refusal| refusal.with_exit(code))?,
        next,
    ))
}

fn note_refusal(
    output: &mut Evidence,
    class: &str,
    hop: usize,
    refusal: Refusal,
) -> Result<(), Failure> {
    let code = field_text(refusal.curl_exit.ok_or("missing"));
    output.note(
        "redirect_refusal",
        format_args!(
            "{class} hop={hop} reason={} curl_exit={code}",
            refusal.reason,
        ),
    )
}

fn note_refused_hop(
    output: &mut Evidence,
    class: &str,
    hop: usize,
    (scheme, host): (&str, &str),
    refusal: Refusal,
) -> Result<(), Failure> {
    let status = refusal.status;
    output.note(
        "redirect_hop",
        format_args!(
            "{class} hop={hop} scheme={scheme} host={host} status={status} location={status}"
        ),
    )?;
    note_refusal(output, class, hop, refusal)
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

    let start = url
        .map_err(|status| Refusal::new(status, "request_url_unavailable"))
        .and_then(|url| {
            let (scheme, origin) =
                endpoint(&url).map_err(|_| Refusal::malformed("invalid_request_url"))?;
            if scheme != "https" {
                return Err(Refusal::malformed("request_scheme_not_https"));
            }
            let origin = origin.to_owned();
            Ok((
                url,
                origin,
                curl.ok_or(Refusal::missing("curl_unavailable"))?,
            ))
        });
    match start {
        Ok((mut url, origin, curl)) => {
            for hop in 0..=MAX_HOPS {
                let response = request(curl, &url);
                let reply = response
                    .as_ref()
                    .map_err(|&error| error)
                    .and_then(|(code, text)| parse_capture(text, *code));
                let endpoint = endpoint(&url).unwrap_or(("malformed", "malformed"));
                let (scheme, host) = endpoint;
                let (reply, next) = match reply {
                    Ok(reply) => reply,
                    Err(refusal) => {
                        let status = refusal.status;
                        note_refused_hop(output, class, hop, endpoint, refusal)?;
                        final_status = Err(status);
                        final_length = Err(status);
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
                if action.is_err() {
                    let code = response.as_ref().ok().and_then(|(code, _)| *code);
                    note_refusal(
                        output,
                        class,
                        hop,
                        Refusal::malformed("invalid_redirect_url").with_exit(code),
                    )?;
                }
                if action != Ok("follow") {
                    break;
                }
                url = next.to_owned();
            }
        }
        Err(refusal) => {
            let status = refusal.status;
            note_refused_hop(output, class, 0, (status, status), refusal)?;
            final_status = Err(status);
            final_length = Err(status);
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
    let by_hash = by_hash_setting(release)?;
    let base = format!("{root}/dists/{suite}/{directory}");
    let signed = signed_package_indexes(release.as_bytes(), suite, directory)?;
    let mut requested = plan.lines().filter_map(planned_uri);
    let selected = requested.find_map(|uri| {
        let filename = uri.strip_prefix(&base)?.strip_prefix('/')?;
        signed.iter().position(|index| index.filename == filename)
    });
    let index = signed.get(selected.unwrap_or(0)).ok_or("missing")?;
    let canonical = format!("{base}/{}", index.filename);
    let by_hash = by_hash
        .unwrap_or(false)
        .then(|| format!("{base}/by-hash/SHA256/{}", index.digest));
    Ok((index.compression, canonical, by_hash))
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
    let (class, canonical, by_hash) = match index {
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
            let class = if compression == "plain" {
                "packages_plain"
            } else {
                "packages_compressed"
            };
            (class, Ok(canonical), by_hash.ok_or("missing"))
        }
        Err(error) => {
            run.note("redirect_index_selection", error)?;
            ("packages_compressed", Err(error), Err(error))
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
        (class, canonical),
        ("packages_by_hash", by_hash),
        ("pool", ordinary.ok_or("missing")),
    ] {
        route(&mut run.output, class, url, curl.as_deref())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
