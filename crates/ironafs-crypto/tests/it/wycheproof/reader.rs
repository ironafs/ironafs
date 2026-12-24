// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reader for the JSON tokens present in the pinned corpus edition.

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Invalid {
    Syntax,
    Field,
    Profile,
    Hex,
    Length,
    Disposition,
    Inventory,
}

pub(super) struct Reader<'a> {
    rest: &'a str,
}

impl<'a> Reader<'a> {
    pub(super) fn new(rest: &'a str) -> Self {
        Self { rest }
    }

    fn skip_space(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\n', '\r', '\t']);
    }

    fn take(&mut self, symbol: char) -> bool {
        self.skip_space();
        if let Some(rest) = self.rest.strip_prefix(symbol) {
            self.rest = rest;
            true
        } else {
            false
        }
    }

    pub(super) fn punct(&mut self, symbol: char) -> Result<(), Invalid> {
        self.take(symbol).then_some(()).ok_or(Invalid::Syntax)
    }

    pub(super) fn string(&mut self) -> Result<&'a str, Invalid> {
        self.punct('"')?;
        let (value, rest) = self.rest.split_once('"').ok_or(Invalid::Syntax)?;
        if !value
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b'\\' || b == b' ')
        {
            return Err(Invalid::Syntax);
        }
        self.rest = rest;
        Ok(value)
    }

    pub(super) fn field(&mut self, name: &str) -> Result<(), Invalid> {
        if self.string()? != name {
            return Err(Invalid::Field);
        }
        self.punct(':')
    }

    pub(super) fn next_field(&mut self, name: &str) -> Result<(), Invalid> {
        self.punct(',')?;
        self.field(name)
    }

    pub(super) fn value(&mut self, expected: &str) -> Result<(), Invalid> {
        (self.string()? == expected)
            .then_some(())
            .ok_or(Invalid::Profile)
    }

    pub(super) fn number(&mut self) -> Result<usize, Invalid> {
        self.skip_space();
        let digits = self.rest.bytes().take_while(u8::is_ascii_digit).count();
        let (text, rest) = self.rest.split_at_checked(digits).ok_or(Invalid::Syntax)?;
        if digits > 1 && text.starts_with('0') {
            return Err(Invalid::Syntax);
        }
        self.rest = rest;
        text.parse().map_err(|_| Invalid::Syntax)
    }

    pub(super) fn array(
        &mut self,
        count: usize,
        mut element: impl FnMut(&mut Self) -> Result<(), Invalid>,
    ) -> Result<(), Invalid> {
        self.punct('[')?;
        for index in 0..count {
            if index > 0 {
                self.punct(',')?;
            }
            if self.take(']') {
                return Err(Invalid::Inventory);
            }
            element(self)?;
        }
        if self.take(',') {
            return Err(Invalid::Inventory);
        }
        self.punct(']')
    }

    pub(super) fn end_object(&mut self) -> Result<(), Invalid> {
        if self.take(',') {
            return Err(Invalid::Field);
        }
        self.punct('}')
    }

    pub(super) fn finish(mut self) -> Result<(), Invalid> {
        self.skip_space();
        self.rest.is_empty().then_some(()).ok_or(Invalid::Syntax)
    }
}
