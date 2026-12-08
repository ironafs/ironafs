// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Plain-text excerpts with bounded, whole-token rendering.

use std::borrow::Cow;

const BYTES: usize = 64 * 1024;
const LINES: usize = 500;

/// Text for a surface with markup and automatic linkification disabled.
pub(crate) struct Excerpt(String);

impl Excerpt {
    /// Borrows the rendered plain text. It conveys no evidence authority.
    pub(crate) fn as_plain_text(&self) -> &str {
        &self.0
    }
}

/// Takes one excerpt, leaving the remainder at a UTF-8 and token boundary.
pub(super) fn chunk(input: &mut &str) -> Excerpt {
    let mut output = String::new();
    let mut lines = 0;
    while let Some((token, rest)) = token(input) {
        if lines == LINES || output.len() + token.len() > BYTES {
            break;
        }
        lines += usize::from(token == "\n");
        output.push_str(&token);
        *input = rest;
    }
    Excerpt(output)
}

fn token(input: &str) -> Option<(Cow<'_, str>, &str)> {
    if let Some(rest) = input.strip_prefix("://") {
        return Some((Cow::Borrowed("[:]//"), rest));
    }
    if let Some((prefix, rest)) = input.split_at_checked(4)
        && prefix.eq_ignore_ascii_case("www.")
    {
        return Some((
            Cow::Owned(format!("{}[.]", prefix.strip_suffix('.')?)),
            rest,
        ));
    }
    if let Some(rest) = input
        .strip_prefix("\r\n")
        .or_else(|| input.strip_prefix('\r'))
    {
        return Some((Cow::Borrowed("\n"), rest));
    }
    let ch = input.chars().next()?;
    let (original, rest) = input.split_at_checked(ch.len_utf8())?;
    let rendered = if ch != '\n' && (ch.is_control() || format_or_separator(ch)) {
        Cow::Owned(format!("\\u{{{:04X}}}", u32::from(ch)))
    } else {
        Cow::Borrowed(original)
    };
    Some((rendered, rest))
}

// Unicode 17.0 General_Category Cf (including Bidi_Control), Zl and Zp.
// https://www.unicode.org/Public/17.0.0/ucd/extracted/DerivedGeneralCategory.txt
pub(super) fn format_or_separator(ch: char) -> bool {
    matches!(u32::from(ch),
        0x00AD | 0x0600..=0x0605 | 0x061C | 0x06DD | 0x070F | 0x0890..=0x0891 |
        0x08E2 | 0x180E | 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x2064 |
        0x2066..=0x206F | 0xFEFF | 0xFFF9..=0xFFFB | 0x110BD | 0x110CD |
        0x13430..=0x1343F | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A |
        0xE0001 | 0xE0020..=0xE007F)
}
