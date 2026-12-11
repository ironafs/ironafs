// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Header-only inventory for a verified stopped-base export.

use std::{fmt, io};

use super::super::{Digest, sha256::Sha256};
use super::{
    INVENTORY_LIMIT, STREAM_LIMIT, archive_path, discard, end_records, field, tar_header, tar_path,
};

const PERL_PATHS: [&str; 2] = ["usr/bin/perl", "usr/bin/perl5.40.1"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::cell::measurement) enum ScanError {
    Malformed,
    Truncated,
    Unsupported,
    Limit,
}

impl From<io::Error> for ScanError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::FileTooLarge => Self::Limit,
            io::ErrorKind::UnexpectedEof => Self::Truncated,
            _ => Self::Malformed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::cell::measurement) struct Member {
    kind: &'static str,
    prefix: &'static str,
    target: &'static str,
    target_prefix: &'static str,
    declared_size: Option<u64>,
}

impl Default for Member {
    fn default() -> Self {
        Self {
            kind: "missing",
            prefix: "none",
            target: "none",
            target_prefix: "none",
            declared_size: None,
        }
    }
}

impl fmt::Display for Member {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            output,
            "{},{},{},{},",
            self.kind, self.prefix, self.target, self.target_prefix
        )?;
        match self.declared_size {
            Some(size) => write!(output, "{size}"),
            None => output.write_str("none"),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::cell::measurement) struct Headers {
    pub(in crate::cell::measurement) bytes: u64,
    pub(in crate::cell::measurement) digest: Digest,
    pub(in crate::cell::measurement) hardlinks: usize,
    pub(in crate::cell::measurement) first_offset: Option<u64>,
    pub(in crate::cell::measurement) perl: [Member; 2],
}

struct Capture<'a> {
    input: &'a mut dyn io::Read,
    digest: Sha256,
    bytes: u64,
    limit: u64,
}

impl io::Read for Capture<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        let remaining = self.limit - self.bytes;
        if remaining == 0 {
            return match self.input.read(&mut [0])? {
                0 => Ok(0),
                _ => Err(io::ErrorKind::FileTooLarge.into()),
            };
        }
        let limit = usize::try_from(remaining)
            .unwrap_or(usize::MAX)
            .min(buffer.len());
        let size = self.input.read(&mut buffer[..limit])?;
        self.bytes += size as u64;
        self.digest.update(&buffer[..size]);
        Ok(size)
    }
}

fn prefix(path: &str) -> &'static str {
    if path.starts_with("./") {
        "dot"
    } else {
        "bare"
    }
}

pub(in crate::cell::measurement) fn observe(
    input: &mut dyn io::Read,
) -> Result<Headers, ScanError> {
    scan(input, STREAM_LIMIT, INVENTORY_LIMIT)
}

fn scan(input: &mut dyn io::Read, limit: u64, max_members: usize) -> Result<Headers, ScanError> {
    use io::Read as _;

    let mut input = Capture {
        input,
        digest: Sha256::new(),
        bytes: 0,
        limit,
    };
    let mut perl = [Member::default(); 2];
    let mut members = 0;
    let mut hardlinks = 0;
    let mut first_offset = None;
    loop {
        let offset = input.bytes;
        let mut header = [0; 512];
        input.read_exact(&mut header)?;
        if header == [0; 512] {
            break;
        }
        if members == max_members {
            return Err(ScanError::Limit);
        }
        members += 1;
        let (magic, kind, size) = tar_header(&header)?;
        let kind_name = match kind {
            0 | b'0' => "file",
            b'1' => "hardlink",
            b'2' => "symlink",
            b'5' => "directory",
            _ => return Err(ScanError::Unsupported),
        };
        if kind_name != "file" && size != 0 {
            return Err(ScanError::Malformed);
        }
        let raw = tar_path(&header, magic, None)?;
        let path = archive_path(&raw)?;
        if kind != b'5' && (path.is_empty() || raw.ends_with('/')) {
            return Err(ScanError::Malformed);
        }
        let link = if kind == b'1' {
            let raw = field(&header[157..257])?;
            let normalized = archive_path(raw)?;
            if normalized.is_empty() || raw.ends_with('/') {
                return Err(ScanError::Malformed);
            }
            first_offset.get_or_insert(offset);
            hardlinks += 1;
            Some((normalized, prefix(raw)))
        } else {
            None
        };
        for (name, member) in PERL_PATHS.into_iter().zip(&mut perl) {
            if path != name {
                continue;
            }
            if member.kind != "missing" {
                return Err(ScanError::Malformed);
            }
            member.kind = kind_name;
            member.prefix = prefix(&raw);
            if let Some((target, form)) = link {
                member.target = if PERL_PATHS
                    .iter()
                    .any(|&peer| peer != name && peer == target)
                {
                    "peer"
                } else {
                    "other"
                };
                member.target_prefix = form;
                member.declared_size = Some(size);
            }
        }
        discard(&mut input, size)?;
        let mut padding = [0; 512];
        let padding = &mut padding[..((512 - size % 512) % 512) as usize];
        input.read_exact(padding)?;
        if padding.iter().any(|&byte| byte != 0) {
            return Err(ScanError::Malformed);
        }
    }
    end_records(&mut input)?;
    if !input.bytes.is_multiple_of(512) {
        return Err(ScanError::Truncated);
    }
    Ok(Headers {
        bytes: input.bytes,
        digest: input.digest.finish(),
        hardlinks,
        first_offset,
        perl,
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::tar;
    use super::*;

    const PERL: &str = "usr/bin/perl";
    const VERSIONED: &str = "usr/bin/perl5.40.1";

    fn observe(mut data: &[u8]) -> Result<Headers, ScanError> {
        super::observe(&mut data)
    }

    #[test]
    fn complete_zero_link_export_hashes_trailing_blocks() {
        let mut archive = tar(&[("sbin/mounts", b'2', "", "/proc/self/mounts")]);
        archive.resize(10 * 1024, 0);
        let result = observe(&archive).unwrap();
        assert_eq!(result.bytes, 10 * 1024);
        let mut hash = Sha256::new();
        hash.update(&archive);
        assert_eq!(result.digest, hash.finish());
        assert_eq!(result.hardlinks, 0);
        assert_eq!(result.first_offset, None);
        assert_eq!(result.perl, [Member::default(); 2]);
    }

    #[test]
    fn perl_relationship_records_orientation_and_dot_prefix() {
        for (name, target, index) in [(PERL, VERSIONED, 0), (VERSIONED, PERL, 1)] {
            let archive = tar(&[
                (target, b'0', "regular", ""),
                (&format!("./{name}"), b'1', "", &format!("./{target}")),
                ("unrelated::name", b'1', "", "unrelated"),
            ]);
            let result = observe(&archive).unwrap();
            assert_eq!(result.hardlinks, 2);
            assert_eq!(result.first_offset, Some(1024));
            assert_eq!(result.perl[index].kind, "hardlink");
            assert_eq!(result.perl[index].prefix, "dot");
            assert_eq!(result.perl[index].target, "peer");
            assert_eq!(result.perl[index].target_prefix, "dot");
            assert_eq!(result.perl[index].declared_size, Some(0));
            assert_eq!(
                result.perl[1 - index].to_string(),
                "file,bare,none,none,none"
            );
            assert!(!format!("{result:?}").contains("unrelated"));
        }
    }

    #[test]
    fn mixed_prefixes_and_non_perl_targets_use_closed_labels() {
        for (name, prefix) in [("usr/bin/perl", "bare"), ("./usr/bin/perl5.40.1", "dot")] {
            let archive = tar(&[(name, b'1', "", "unrelated::name")]);
            let result = observe(&archive).unwrap();
            let member = result
                .perl
                .into_iter()
                .find(|entry| entry.kind == "hardlink")
                .unwrap();
            assert_eq!(
                member.to_string(),
                format!("hardlink,{prefix},other,bare,0")
            );
        }
    }

    #[test]
    fn rejects_ambiguous_and_malformed_metadata() {
        for archive in [
            tar(&[(PERL, b'0', "", ""), ("./usr/bin/perl", b'0', "", "")]),
            tar(&[("/usr/bin/perl", b'0', "", "")]),
            tar(&[("", b'0', "", "")]),
            tar(&[("./.", b'2', "", "/proc/self/mounts")]),
            tar(&[(PERL, b'1', "", "/usr/bin/perl5.40.1")]),
            tar(&[(PERL, b'1', "payload", VERSIONED)]),
        ] {
            assert_eq!(observe(&archive), Err(ScanError::Malformed));
        }
        for archive in [
            Vec::new(),
            tar(&[("file", b'0', "", "")])[..1024].to_vec(),
            tar(&[("file", b'0', "payload", "")])[..518].to_vec(),
        ] {
            assert_eq!(observe(&archive), Err(ScanError::Truncated));
        }
        let mut archive = tar(&[("file", b'0', "a", "")]);
        archive[513] = 1;
        assert_eq!(observe(&archive), Err(ScanError::Malformed));
        let mut archive = tar(&[("file", b'0', "", "")]);
        archive[0] = b'X';
        assert_eq!(observe(&archive), Err(ScanError::Malformed));
        let mut archive = tar(&[("file", b'0', "", "")]);
        archive.extend([0; 100]);
        assert_eq!(observe(&archive), Err(ScanError::Truncated));
        archive.extend([1; 412]);
        assert_eq!(observe(&archive), Err(ScanError::Malformed));
    }

    #[test]
    fn refuses_unsupported_headers_and_bounds() {
        for kind in *b"xgLKS36?" {
            assert_eq!(
                observe(&tar(&[("name", kind, "", "")])),
                Err(ScanError::Unsupported)
            );
        }
        let mut native = tar(&[("file", b'0', "", "")]);
        native[124] = 128;
        native[148..156].fill(b' ');
        let checksum: u32 = native[..512].iter().copied().map(u32::from).sum();
        native[148..156].copy_from_slice(format!("{checksum:06o}\0 ").as_bytes());
        assert_eq!(observe(&native), Err(ScanError::Malformed));

        let archive = tar(&[("file1", b'0', "a", ""), ("file2", b'0', "b", "")]);
        assert_eq!(
            scan(&mut archive.as_slice(), 8192, 1),
            Err(ScanError::Limit)
        );
        assert_eq!(
            scan(&mut archive.as_slice(), 1024, 4),
            Err(ScanError::Limit)
        );
    }
}
