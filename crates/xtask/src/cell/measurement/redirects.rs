// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded host observations of the pinned snapshot's HTTP routes.

use std::fmt::Write as _;

use super::host_tools::{OutputCapture, capture_output, scrubbed, system_tool};
use super::identity::{Field, field_text};
use super::quota_evidence::signed_package_indexes;
use super::*;

const HEADER_LIMIT: usize = 32 << 10;
const MAX_HOPS: usize = 5;
const REDIRECT_URL_TAG: &str = "redirect-url=";
const META_MARKER: &str = "\nredirect-meta=";
const HEADER_PREFIX_LIMIT: usize = 512;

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

fn request(curl: &Path, url: &str) -> RedirectResult<OutputCapture> {
    let mut command = scrubbed(curl);
    let write_out = format!(
        "{META_MARKER}%{{http_version}} %{{response_code}} %{{num_headers}}\n{REDIRECT_URL_TAG}%{{redirect_url}}\n"
    );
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
    capture_output(
        &mut command,
        None,
        HEADER_LIMIT + REDIRECT_URL_TAG.len() + 64,
    )
    .map_err(|_| Refusal::missing("curl_run_failed"))
}

fn decode_capture(capture: &OutputCapture) -> RedirectResult<&str> {
    let code = capture.code;
    // Curl can refuse an oversized body after it has received the headers.
    if capture.capped {
        return Err(Refusal::malformed("header_output_limit").with_exit(code));
    }
    if capture.bytes.is_empty() {
        return Err(Refusal::missing("curl_no_output").with_exit(code));
    }
    if !matches!(code, Some(0 | 28 | 63)) {
        return Err(Refusal::missing("curl_unexpected_exit").with_exit(code));
    }
    std::str::from_utf8(&capture.bytes)
        .map_err(|_| Refusal::malformed("invalid_header_utf8").with_exit(code))
}

fn parse_capture(text: &str, code: Option<i32>) -> RedirectResult<(Reply<'_>, &str)> {
    let invalid = |reason| Refusal::malformed(reason).with_exit(code);
    let text = text
        .strip_suffix('\n')
        .ok_or_else(|| invalid("unterminated_write_out"))?;
    let (headers_and_meta, next) = text
        .rsplit_once('\n')
        .ok_or_else(|| invalid("missing_write_out_marker"))?;
    let next = next
        .strip_prefix(REDIRECT_URL_TAG)
        .ok_or_else(|| invalid("missing_write_out_marker"))?;
    let (headers, _) = headers_and_meta
        .rsplit_once(META_MARKER)
        .ok_or_else(|| invalid("missing_write_out_metadata"))?;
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
    host: &str,
    capture: Option<&OutputCapture>,
) -> Result<(), Failure> {
    let code = field_text(refusal.curl_exit.ok_or("missing"));
    output.note(
        "redirect_refusal",
        format_args!(
            "{class} hop={hop} reason={} curl_exit={code}",
            refusal.reason,
        ),
    )?;
    note_capture_diagnostic(output, class, hop, host, capture)
}

fn header_prefix(headers: &[u8], host: &str) -> String {
    let mut remaining = HEADER_PREFIX_LIMIT;
    let mut escaped = String::new();
    let mut lines = headers.split_inclusive(|&byte| byte == b'\n').peekable();
    while let Some(line) = lines.next_if(|_| remaining > 0) {
        let line = line.get(..remaining).unwrap_or(line);
        remaining -= line.len();
        let field = header_field(line);
        let folded = lines.peek().is_some_and(|line| is_continuation(line));
        let public = public_header(line, field, host, folded)
            && !lines
                .clone()
                .take_while(|line| is_continuation(line))
                .any(contains_url);
        escape_header_line(&mut escaped, line, field.map(|(name, _)| name), public);
        while let Some(line) = lines.next_if(|line| remaining > 0 && is_continuation(line)) {
            let line = line.get(..remaining).unwrap_or(line);
            remaining -= line.len();
            escape_header_line(&mut escaped, line, None, public);
        }
    }
    escaped
}

fn is_continuation(line: &[u8]) -> bool {
    matches!(line.first(), Some(b' ' | b'\t'))
}

fn header_field(line: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut parts = line.splitn(2, |&byte| byte == b':');
    let name = parts.next()?.trim_ascii();
    let value = parts.next()?.trim_ascii();
    (!is_continuation(line)
        && !name.is_empty()
        && name
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_\x60|~".contains(byte)))
    .then_some((name, value))
}

fn public_header(line: &[u8], field: Option<(&[u8], &[u8])>, host: &str, folded: bool) -> bool {
    let Some((name, value)) = field else {
        let mut words = line.splitn(2, |&byte| matches!(byte, b' ' | b'\t'));
        let status_line = words
            .next()
            .and_then(|word| word.strip_prefix(b"HTTP/"))
            .is_some_and(|version| {
                !version.is_empty()
                    && version
                        .iter()
                        .all(|byte| byte.is_ascii_digit() || *byte == b'.')
            })
            && words.next().is_some();
        return !folded && (line.trim_ascii().is_empty() || status_line && !contains_url(line));
    };
    if name.eq_ignore_ascii_case(b"Location") {
        // A folded URI introduces whitespace. A clipped one is incomplete.
        return !folded
            && line.ends_with(b"\n")
            && std::str::from_utf8(value).is_ok_and(|uri| {
                safe_location(uri)
                    && (uri.starts_with('/') && !uri.starts_with("//")
                        || endpoint(uri).is_ok_and(|(scheme, authority)| {
                            scheme == "https" && authority.eq_ignore_ascii_case(host)
                        }))
            });
    }
    [
        b"content-length".as_slice(),
        b"transfer-encoding",
        b"content-type",
        b"date",
        b"server",
        b"via",
        b"connection",
    ]
    .iter()
    .any(|header| name.eq_ignore_ascii_case(header))
        && !contains_url(value)
}

fn contains_url(bytes: &[u8]) -> bool {
    bytes.windows(2).any(|bytes| bytes == b"//")
}

fn escape_header_line(output: &mut String, line: &[u8], name: Option<&[u8]>, public: bool) {
    if public {
        escape_header_bytes(output, line);
        return;
    }
    if let Some(name) = name {
        escape_header_bytes(output, name);
        output.push_str(": ");
    }
    output.push_str("<redacted>");
    if line.ends_with(b"\r\n") {
        escape_header_bytes(output, b"\r\n");
    } else if line.ends_with(b"\n") {
        escape_header_bytes(output, b"\n");
    }
}

fn escape_header_bytes(output: &mut String, bytes: &[u8]) {
    for &byte in bytes {
        if (b' '..=b'~').contains(&byte) {
            output.push(char::from(byte));
        } else {
            let _ = write!(output, r"\x{byte:02x}");
        }
    }
}

fn note_capture_diagnostic(
    output: &mut Evidence,
    class: &str,
    hop: usize,
    host: &str,
    capture: Option<&OutputCapture>,
) -> Result<(), Failure> {
    let Some(capture) = capture else {
        return output.note("redirect_capture", format_args!(
            "{class} hop={hop} capture_bytes=missing curl_exit=missing http_version=missing response_code=missing num_headers=missing header_prefix=missing"
        ));
    };
    let bytes = capture.bytes.as_slice();
    let marker = META_MARKER.as_bytes();
    let meta_offset = bytes
        .windows(marker.len())
        .rposition(|window| window == marker);
    let (headers, meta) = if let Some(offset) = meta_offset {
        let (headers, trailer) = bytes.split_at(offset);
        let meta = trailer
            .get(marker.len()..)
            .and_then(|tail| tail.split(|&byte| byte == b'\n').next());
        (headers, meta)
    } else {
        // Suppress any standalone URL footer if curl omitted the metadata line.
        let headers = bytes
            .windows(REDIRECT_URL_TAG.len() + 1)
            .rposition(|window| window.strip_prefix(b"\n") == Some(REDIRECT_URL_TAG.as_bytes()))
            .and_then(|offset| bytes.get(..offset))
            .unwrap_or(bytes);
        (headers, None)
    };
    let (http_version, response_code, num_headers) = response_metadata(meta);
    let count = if capture.capped { "at_least" } else { "exact" };
    let prefix = header_prefix(headers, host);
    output.note("redirect_capture", format_args!(
        "{class} hop={hop} capture_bytes={} count={count} curl_exit={} http_version={http_version} response_code={response_code} num_headers={num_headers} header_prefix={prefix}",
        bytes.len(), field_text(capture.code.ok_or("missing")),
    ))
}

fn response_metadata(meta: Option<&[u8]>) -> (&str, &str, String) {
    let text = meta
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .unwrap_or("");
    let mut fields = text.split_ascii_whitespace();
    let version = fields.next().filter(|value| {
        matches!(
            *value,
            "0" | "1" | "1.0" | "1.1" | "2" | "2.0" | "3" | "3.0"
        )
    });
    let code = fields
        .next()
        .filter(|value| value.len() == 3 && value.bytes().all(|byte| byte.is_ascii_digit()));
    let headers = fields.next().and_then(|value| value.parse::<u32>().ok());
    (
        version.unwrap_or("missing"),
        code.unwrap_or("missing"),
        field_text(headers.ok_or("missing")),
    )
}

fn note_refused_hop(
    output: &mut Evidence,
    class: &str,
    hop: usize,
    (scheme, host): (&str, &str),
    refusal: Refusal,
    capture: Option<&OutputCapture>,
) -> Result<(), Failure> {
    let status = refusal.status;
    output.note(
        "redirect_hop",
        format_args!(
            "{class} hop={hop} scheme={scheme} host={host} status={status} location={status}"
        ),
    )?;
    note_refusal(output, class, hop, refusal, host, capture)
}

fn follow_redirect(
    output: &mut Evidence,
    class: &str,
    hop: usize,
    reply: &Reply<'_>,
    (origin, host, next): (&str, &str, &str),
    capture: Option<&OutputCapture>,
) -> Result<bool, Failure> {
    let code = capture.and_then(|capture| capture.code);
    if !(300..400).contains(&reply.status) || reply.location.is_none() {
        let reason = if (300..400).contains(&reply.status) {
            "missing_location"
        } else {
            "unexpected_http_status"
        };
        note_refusal(
            output,
            class,
            hop,
            Refusal::missing(reason).with_exit(code),
            host,
            capture,
        )?;
        return Ok(false);
    }
    let action = redirect_action(origin, next, hop);
    let (next_scheme, next_host) = endpoint(next).unwrap_or(("malformed", "malformed"));
    output.note(
        "redirect_target",
        format_args!(
            "{class} hop={hop} scheme={next_scheme} host={next_host} action={}",
            field_text(action)
        ),
    )?;
    let refusal = match action {
        Ok("follow") => return Ok(true),
        Ok(reason) => Refusal::missing(reason),
        Err(_) => Refusal::malformed("invalid_redirect_url"),
    };
    note_refusal(output, class, hop, refusal.with_exit(code), host, capture)?;
    Ok(false)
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
                    .and_then(|capture| parse_capture(decode_capture(capture)?, capture.code));
                let endpoint = endpoint(&url).unwrap_or(("malformed", "malformed"));
                let (scheme, host) = endpoint;
                let (reply, next) = match reply {
                    Ok(reply) => reply,
                    Err(refusal) => {
                        let status = refusal.status;
                        note_refused_hop(
                            output,
                            class,
                            hop,
                            endpoint,
                            refusal,
                            response.as_ref().ok(),
                        )?;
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
                let capture = response.as_ref().ok();
                if !follow_redirect(output, class, hop, &reply, (&origin, host, next), capture)? {
                    break;
                }
                url = next.to_owned();
            }
        }
        Err(refusal) => {
            let status = refusal.status;
            note_refused_hop(output, class, 0, (status, status), refusal, None)?;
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
