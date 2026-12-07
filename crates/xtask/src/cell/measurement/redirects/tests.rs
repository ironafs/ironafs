// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixtures for curl capture framing and redirect refusal evidence.

use super::*;

#[test]
fn redirect_capture_parses_complete_synthetic_header_blocks() {
    for (fixture, code, status, location, length, next) in [
        (
            "HTTP/2 200\r\ncontent-length: 161704\r\n\r\n\nredirect-meta=2 200 7\nredirect-url=\n",
            Some(63),
            200,
            None,
            Some(161_704),
            "",
        ),
        (
            "HTTP/1.1 302 Found\nLocation: /file/example\nContent-Length: 0\n\n\nredirect-meta=2 200 7\nredirect-url=https://snapshot.debian.org/file/example\n",
            Some(0),
            302,
            Some("/file/example"),
            Some(0),
            "https://snapshot.debian.org/file/example",
        ),
        (
            "HTTP/1.1 103 Early Hints\r\nLink: </file/example>\r\n\r\nHTTP/3 200\r\ncontent-length: 9678380\r\n\r\n\nredirect-meta=2 200 7\nredirect-url=\n",
            Some(63),
            200,
            None,
            Some(9_678_380),
            "",
        ),
    ] {
        let captured = OutputCapture {
            code,
            bytes: fixture.as_bytes().to_vec(),
            capped: false,
        };
        let (reply, redirect) = parse_capture(decode_capture(&captured).unwrap(), code).unwrap();
        assert_eq!(
            (reply.status, reply.location, reply.length, redirect),
            (status, location, length, next)
        );
    }
}

#[test]
fn redirect_capture_distinguishes_truncated_headers_and_missing_write_out() {
    for (fixture, reason) in [
        (
            "HTTP/2 200\r\ncontent-length: 161704\r\n\nredirect-meta=2 200 7\nredirect-url=\n",
            "unterminated_header_block",
        ),
        (
            "HTTP/2 200\r\ncontent-length: 161704\r\n\r\n",
            "missing_write_out_marker",
        ),
        (
            "HTTP/2 200\r\ncontent-length: 161704\r\n\r\n\nredirect-meta=2 200 7\nredirect-url=",
            "unterminated_write_out",
        ),
    ] {
        let Err(refusal) = parse_capture(fixture, Some(63)) else {
            panic!("accepted {fixture:?}")
        };
        assert_eq!(
            refusal,
            Refusal {
                status: "malformed",
                reason,
                curl_exit: Some(63)
            }
        );
    }
}

#[test]
fn redirect_capture_distinguishes_refused_header_forms() {
    for (headers, reason) in [
        (
            "HTTP/1.1 200 Connection established\r\n\r\nHTTP/2 200\r\n\r\n",
            "unexpected_proxy_connect",
        ),
        ("HTTP/2.0 200\r\n\r\n", "unsupported_http_version"),
        ("HTTP/2 XX\r\n\r\n", "invalid_status_code"),
        (
            "HTTP/2 200\r\ninvalid header\r\n\r\n",
            "invalid_header_line",
        ),
        (
            "HTTP/2 200\r\ncontent-length: 5\r\ncontent-length: 5\r\n\r\n",
            "duplicate_content_length",
        ),
        (
            "HTTP/2 200\r\ncontent-length: invalid\r\n\r\n",
            "invalid_content_length",
        ),
        (
            "HTTP/2 302\r\nlocation: /private?token=value\r\n\r\n",
            "invalid_location",
        ),
        (
            "HTTP/2 302\r\nlocation: /file/first\r\nlocation: /file/second\r\n\r\n",
            "duplicate_location",
        ),
        (
            "HTTP/2 200\r\n\r\nHTTP/2 200\r\n\r\n",
            "unexpected_extra_header_block",
        ),
        (
            "HTTP/2 200\r\n\r\nunexpected bytes\r\n",
            "unexpected_data_after_headers",
        ),
    ] {
        let fixture = format!("{headers}\nredirect-meta=2 200 7\nredirect-url=\n");
        let Err(refusal) = parse_capture(&fixture, Some(0)) else {
            panic!("accepted {headers:?}")
        };
        assert_eq!(
            refusal,
            Refusal {
                status: "malformed",
                reason,
                curl_exit: Some(0)
            }
        );
    }
}

#[test]
fn redirect_capture_distinguishes_bounded_output_failures() {
    for (bytes, capped, status, reason, code) in [
        (
            b"partial".as_slice(),
            true,
            "malformed",
            "header_output_limit",
            None,
        ),
        (&[0xff], false, "malformed", "invalid_header_utf8", Some(63)),
        (b"", false, "missing", "curl_no_output", Some(28)),
        (
            b"partial",
            false,
            "missing",
            "curl_unexpected_exit",
            Some(7),
        ),
    ] {
        let capture = OutputCapture {
            bytes: bytes.to_vec(),
            code,
            capped,
        };
        assert_eq!(
            decode_capture(&capture),
            Err(Refusal {
                status,
                reason,
                curl_exit: code
            })
        );
    }
}

#[test]
fn redirect_capture_pairs_framed_refusal_with_escaped_capture() {
    let fake = crate::cell::runtime::tests::FakeRun::strict();
    let (result, frame) =
        super::super::tests::trace_evidence("redirect-refusal", Engine::Docker, fake, |trace| {
            let fixture =
                "HTTP/2 200\r\nServer: opaque\r\n\nredirect-meta=2 200 7\nredirect-url=\n";
            let Err(refusal) = parse_capture(fixture, Some(63)) else {
                panic!("accepted truncated headers")
            };
            note_refused_hop(
                &mut trace.output,
                "ca",
                1,
                ("https", "snapshot.debian.org"),
                refusal,
                Some(&OutputCapture {
                    bytes: fixture.as_bytes().to_vec(),
                    code: Some(63),
                    capped: false,
                }),
            )?;
            trace.output.finish(Decision::Inconclusive)
        });
    result.unwrap();
    assert!(
        frame.contains("redirect_refusal=ca hop=1 reason=unterminated_header_block curl_exit=63\n")
    );
    assert!(frame.contains("redirect_hop=ca hop=1 scheme=https host=snapshot.debian.org status=malformed location=malformed\n"));
    assert!(frame.contains(r"header_prefix=HTTP/2 200\x0d\x0aServer: opaque\x0d\x0a"));
    assert!(
        super::super::evidence::verify(
            &frame,
            "0123456789abcdef0123456789abcdef01234567",
            "ubuntu-24.04"
        )
        .is_ok()
    );
}

#[test]
fn redirect_capture_refusal_logs_a_bounded_public_prefix_and_curl_metadata() {
    let mut raw = b"HTTP/2 200\r\nServer: /private-fixture/path\0\xff\r\nLocation: https://snapshot.debian.org/file/public\r\nSet-Cookie: internal-value\r\n continuation-value\r\nLink: <https://example.test/?credential=private>\r\nContent-Type: ".to_vec();
    raw.resize(512, b'a');
    raw.extend_from_slice(b"beyond-prefix\r\n\nredirect-meta=2 200 7\nredirect-url=https://snapshot.debian.org/private?never-log=yes\n");
    let capture = OutputCapture {
        bytes: raw,
        code: Some(63),
        capped: false,
    };
    let expected_bytes = capture.bytes.len();
    let fake = crate::cell::runtime::tests::FakeRun::strict();
    let (result, frame) = super::super::tests::trace_evidence(
        "redirect-capture-prefix",
        Engine::Docker,
        fake,
        |trace| {
            trace
                .output
                .sanitizer
                .add_path(Path::new("/private-fixture"), "<private-target>");
            note_capture_diagnostic(
                &mut trace.output,
                "ca",
                1,
                "snapshot.debian.org",
                Some(&capture),
            )?;
            trace.output.finish(Decision::Inconclusive)
        },
    );
    result.unwrap();
    let line = frame
        .lines()
        .find(|line| line.starts_with("redirect_capture="))
        .unwrap();
    assert!(line.contains(&format!("capture_bytes={expected_bytes}")));
    assert!(line.contains("curl_exit=63 http_version=2 response_code=200 num_headers=7"));
    assert!(line.contains(r"HTTP/2 200\x0d\x0aServer: <private-target>/path\x00\xff\x0d\x0a"));
    assert!(line.contains("Location: https://snapshot.debian.org/file/public"));
    assert!(!line.contains("internal-value"));
    assert!(!line.contains("continuation-value"));
    assert!(!line.contains("credential=private"));
    assert!(!line.contains("beyond-prefix"));
    assert!(line.ends_with('a'));
    assert!(
        super::super::evidence::verify(
            &frame,
            "0123456789abcdef0123456789abcdef01234567",
            "ubuntu-24.04"
        )
        .is_ok()
    );
}

#[test]
fn redirect_capture_evaluates_folded_values_with_their_header() {
    let headers = b"HTTP/2 302\r\nLocation: /file/example\r\n\t?token=fixture\r\nServer: example\r\n\thttps://other.example\r\nVia: 1.1\r\n proxy.example\r\n\r\n";
    assert_eq!(
        header_prefix(headers, "snapshot.debian.org"),
        concat!(
            r"HTTP/2 302\x0d\x0aLocation: <redacted>\x0d\x0a<redacted>\x0d\x0a",
            r"Server: <redacted>\x0d\x0a<redacted>\x0d\x0a",
            r"Via: 1.1\x0d\x0a proxy.example\x0d\x0a\x0d\x0a",
        )
    );
}

#[test]
fn redirect_capture_allows_only_named_header_values() {
    let headers = b"HTTP/1.1 302 Redirect: Found\r\nlocATion: /file/example\r\nContent-Length: 0\r\nTransfer-Encoding: chunked\r\nContent-Type: text/plain\r\nDate: Mon, 07 Dec 2026 10:00:00 GMT\r\nServer: example\r\nVia: 1.1 example\r\nConnection: close\r\nX-Api-Key: fixture-one\r\nAuthorization: fixture-two\r\nX-Other: fixture-three\r\n\r\n";
    assert_eq!(
        header_prefix(headers, "snapshot.debian.org"),
        concat!(
            r"HTTP/1.1 302 Redirect: Found\x0d\x0alocATion: /file/example\x0d\x0a",
            r"Content-Length: 0\x0d\x0aTransfer-Encoding: chunked\x0d\x0a",
            r"Content-Type: text/plain\x0d\x0aDate: Mon, 07 Dec 2026 10:00:00 GMT\x0d\x0a",
            r"Server: example\x0d\x0aVia: 1.1 example\x0d\x0aConnection: close\x0d\x0a",
            r"X-Api-Key: <redacted>\x0d\x0aAuthorization: <redacted>\x0d\x0aX-Other: <redacted>\x0d\x0a\x0d\x0a",
        )
    );
}

fn short_capture_line(name: &str, bytes: &[u8]) -> String {
    assert!(bytes.len() < HEADER_PREFIX_LIMIT);
    let capture = OutputCapture {
        bytes: bytes.to_vec(),
        code: Some(63),
        capped: false,
    };
    let fake = crate::cell::runtime::tests::FakeRun::strict();
    let (result, frame) =
        super::super::tests::trace_evidence(name, Engine::Docker, fake, |trace| {
            note_capture_diagnostic(
                &mut trace.output,
                "ca",
                1,
                "snapshot.debian.org",
                Some(&capture),
            )?;
            trace.output.finish(Decision::Inconclusive)
        });
    result.unwrap();
    frame
        .lines()
        .find(|line| line.starts_with("redirect_capture="))
        .unwrap()
        .to_owned()
}

#[test]
fn redirect_capture_suppresses_the_complete_trailer() {
    let raw = b"HTTP/2 200\r\nContent-Length: 0\r\n\r\n\nredirect-meta=2 200 1\nredirect-url=https://snapshot.debian.org/file/example?query=fixture\n";
    assert_eq!(
        short_capture_line("redirect-short-trailer", raw),
        format!(
            r"redirect_capture=ca hop=1 capture_bytes={} count=exact curl_exit=63 http_version=2 response_code=200 num_headers=1 header_prefix=HTTP/2 200\x0d\x0aContent-Length: 0\x0d\x0a\x0d\x0a",
            raw.len()
        )
    );
}

#[test]
fn redirect_capture_suppresses_the_url_trailer_without_metadata() {
    let raw = b"HTTP/2 200\r\nContent-Length: 0\r\n\r\n\nredirect-url=https://snapshot.debian.org/file/example?query=fixture\n";
    assert_eq!(
        short_capture_line("redirect-short-url-trailer", raw),
        format!(
            r"redirect_capture=ca hop=1 capture_bytes={} count=exact curl_exit=63 http_version=missing response_code=missing num_headers=missing header_prefix=HTTP/2 200\x0d\x0aContent-Length: 0\x0d\x0a\x0d\x0a",
            raw.len()
        )
    );
}
