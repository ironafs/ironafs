// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared XDR framing for the volume and file-service calls.

use alloc::vec::Vec;

use ironafs_xdr::{Classified, Decode, Decoder, Encode, Encoder, Message, MessageType, Sizer};

use crate::{Error, ErrorKind, Procedure};

pub mod fs;
pub mod vl;

impl Procedure {
    const fn error(self, kind: ErrorKind, field: &'static str) -> Error {
        Error {
            kind,
            procedure: self,
            field,
        }
    }
}

/// A fixed reply or fixed part of a reply, borrowed without a reservation.
/// Semantic checks consume its words after XDR has verified the exact extent.
struct Fixed<'a, const N: usize, const CAP: u32>(&'a [u8; N]);

impl<const N: usize, const CAP: u32> Classified for Fixed<'_, N, CAP> {
    const SECRET: bool = false;
}

impl<const N: usize, const CAP: u32> MessageType for Fixed<'_, N, CAP> {
    const MESSAGE: Message = Message {
        name: "fixed reply",
        cap: CAP,
        budget: 0,
    };
}

impl<'a, const N: usize, const CAP: u32> Decode<'a> for Fixed<'a, N, CAP> {
    const S_MIN: u64 = N as u64;
    const DEPTH: u32 = 0;
    const HEAP_RATIO: Option<u64> = Some(0);
    const RESERVATIONS: Option<u64> = Some(0);

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, ironafs_xdr::Error> {
        decoder.fixed_opaque().map(Self)
    }
}

fn fixed_reply<const N: usize, const CAP: u32>(
    bytes: &[u8],
    procedure: Procedure,
) -> Result<&[u8; N], Error> {
    ironafs_xdr::decode::<Fixed<'_, N, CAP>>(bytes)
        .map(|frame| frame.0)
        .map_err(|_| procedure.error(ErrorKind::ReplyInvalid, "reply"))
}

/// A request consisting entirely of XDR words.
struct WordRequest<'a, const CAP: u32>(&'a [u32]);

impl<const CAP: u32> Classified for WordRequest<'_, CAP> {
    const SECRET: bool = false;
}

impl<const CAP: u32> MessageType for WordRequest<'_, CAP> {
    const MESSAGE: Message = Message {
        name: "word request",
        cap: CAP,
        budget: 0,
    };
}

impl<const CAP: u32> Encode for WordRequest<'_, CAP> {
    fn size(&self, sizer: &Sizer) -> Result<(), ironafs_xdr::Error> {
        sizer.fixed_array(self.0)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), ironafs_xdr::Error> {
        encoder.put_fixed_array(self.0)
    }
}

fn encode_words<const N: usize, const CAP: u32>(
    words: [u32; N],
    procedure: Procedure,
) -> Result<Vec<u8>, Error> {
    encode_word_slice::<CAP>(&words, procedure)
}

fn encode_word_slice<const CAP: u32>(
    words: &[u32],
    procedure: Procedure,
) -> Result<Vec<u8>, Error> {
    ironafs_xdr::encode(&WordRequest::<CAP>(words))
        .map_err(|_| procedure.error(ErrorKind::RequestInvalid, "request"))
}
