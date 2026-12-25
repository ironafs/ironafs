// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Message-wide aggregate cap tests for nested extension lists
//! (`docs/specs/xdr.md`, 5.2, point 11; `docs/specs/local-ipc.md`, 5.1.7,
//! point 6, 5.2, points 3 to 6, and 10.3 `nested_extension_caps`).
//!
//! All synthetic lists stay within 16 items, 1,024 value bytes per item and
//! 4,096 value bytes per list (within `ipc.extension_list`'s 16,576-byte
//! XDR array cap and `vfs-contract.md` 5.2, point 5).

use std::mem::size_of;

use ironafs_xdr::limits::INLINE_MAX;
use ironafs_xdr::{
    AggregateCap, BorrowedBytes, BorrowedWord, Cap, Classified, Decode, Decoder, Encode, Encoder,
    Error, ErrorKind, Message, MessageType, Reservation, Sizer, array_heap_ratio,
    array_reservations, decode, decode_traced, encode, encode_into, encoded_len, proven,
};

use crate::support::heap::{Append, Gather, Text};
use crate::support::{assert_empty_in_place, encoded, hex, traced, traced_with_budget};

const EXT_VALUE: Cap = Cap {
    name: "ipc.extension.value",
    bound: Some(1_024),
    bytes: 1_024,
};

const EXT_LIST: Cap = Cap {
    name: "ipc.extension_list",
    bound: Some(16),
    bytes: 16_576,
};

const MSG_EXTENSIONS: AggregateCap = AggregateCap {
    name: "ipc.message.extensions",
    limit: 64,
};

const MSG_EXTENSION_BYTES: AggregateCap = AggregateCap {
    name: "ipc.message.extension_bytes",
    limit: 16_384,
};

/// Control request body cap (65,536 − 16 envelope bytes) with budget 4 × cap.
const NESTED_MESSAGE: Message = Message {
    name: "test.ipc.nested_extensions",
    cap: 65_520,
    budget: 262_080,
};

/// A tighter frame cap (4 bytes below four lists of four 1,024-byte items)
/// to check that enclosing message caps still reject exact aggregate bounds.
const TIGHT_MESSAGE: Message = Message {
    name: "test.ipc.tight_nested",
    cap: 16_588,
    budget: 262_080,
};

/// Enclosing array cap for nested list-inside-array tests.
const HOLDERS_CAP: Cap = Cap {
    name: "test.ipc.holders",
    bound: Some(8),
    bytes: 32_768,
};

const SECRET_NESTED_MESSAGE: Message = Message {
    name: "test.ipc.secret_nested_extensions",
    cap: 65_520,
    budget: 262_080,
};

// ---- Aggregate-checked owned nested extension types ----

#[derive(Clone, Debug, PartialEq, Eq)]
struct Extension {
    tag: u32,
    critical: bool,
    value: Vec<u8>,
}

impl<'a> Decode<'a> for Extension {
    const S_MIN: u64 = 12;
    const DEPTH: u32 = 1;
    const HEAP_RATIO: Option<u64> = Some(1);
    const RESERVATIONS: Option<u64> = Some(1);

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        Ok(Self {
            tag: decoder.read_u32()?,
            critical: decoder.read_bool("ipc.extension.critical")?,
            value: decoder.opaque_owned_aggregate(&EXT_VALUE, &MSG_EXTENSION_BYTES)?,
        })
    }
}

impl Classified for Extension {
    const SECRET: bool = false;
}

impl Encode for Extension {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.put(&self.tag)?;
        sizer.charge(Ok(4))?;
        sizer.opaque_aggregate(&EXT_VALUE, self.value.len(), &MSG_EXTENSION_BYTES)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put_u32(self.tag)?;
        encoder.put_bool(self.critical)?;
        encoder.put_opaque_aggregate(&EXT_VALUE, &self.value, &MSG_EXTENSION_BYTES)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Leaf {
    ext: Vec<Extension>,
}

impl<'a> Decode<'a> for Leaf {
    const S_MIN: u64 = 4;
    const DEPTH: u32 = 2 + Extension::DEPTH;
    const HEAP_RATIO: Option<u64> = array_heap_ratio::<Extension>();
    const RESERVATIONS: Option<u64> = array_reservations::<Extension>();

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        Ok(Self {
            ext: decoder.array_aggregate(&EXT_LIST, &MSG_EXTENSIONS)?,
        })
    }
}

impl Classified for Leaf {
    const SECRET: bool = false;
}

impl Encode for Leaf {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.array_aggregate(&EXT_LIST, &self.ext, &MSG_EXTENSIONS)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put_array_aggregate(&EXT_LIST, &self.ext, &MSG_EXTENSIONS)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Branch {
    left: Leaf,
    right: Leaf,
    ext: Vec<Extension>,
}

impl<'a> Decode<'a> for Branch {
    const S_MIN: u64 = 12;
    const DEPTH: u32 = 1 + Leaf::DEPTH;
    const HEAP_RATIO: Option<u64> = Leaf::HEAP_RATIO;
    const RESERVATIONS: Option<u64> = Leaf::RESERVATIONS;

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        Ok(Self {
            left: Leaf::decode(decoder)?,
            right: Leaf::decode(decoder)?,
            ext: decoder.array_aggregate(&EXT_LIST, &MSG_EXTENSIONS)?,
        })
    }
}

impl Classified for Branch {
    const SECRET: bool = false;
}

impl Encode for Branch {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.put(&self.left)?;
        sizer.put(&self.right)?;
        sizer.array_aggregate(&EXT_LIST, &self.ext, &MSG_EXTENSIONS)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put(&self.left)?;
        encoder.put(&self.right)?;
        encoder.put_array_aggregate(&EXT_LIST, &self.ext, &MSG_EXTENSIONS)
    }
}

/// Five nested extension lists across three structure levels.
#[derive(Clone, Debug, PartialEq, Eq)]
struct NestedMessage {
    first: Branch,
    second: Leaf,
    ext: Vec<Extension>,
}

impl<'a> Decode<'a> for NestedMessage {
    const S_MIN: u64 = 20;
    const DEPTH: u32 = 1 + Branch::DEPTH;
    const HEAP_RATIO: Option<u64> = Branch::HEAP_RATIO;
    const RESERVATIONS: Option<u64> = Branch::RESERVATIONS;

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        Ok(Self {
            first: Branch::decode(decoder)?,
            second: Leaf::decode(decoder)?,
            ext: decoder.array_aggregate(&EXT_LIST, &MSG_EXTENSIONS)?,
        })
    }
}

impl Classified for NestedMessage {
    const SECRET: bool = false;
}

impl MessageType for NestedMessage {
    const MESSAGE: Message = NESTED_MESSAGE;
}

impl Encode for NestedMessage {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.put(&self.first)?;
        sizer.put(&self.second)?;
        sizer.array_aggregate(&EXT_LIST, &self.ext, &MSG_EXTENSIONS)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put(&self.first)?;
        encoder.put(&self.second)?;
        encoder.put_array_aggregate(&EXT_LIST, &self.ext, &MSG_EXTENSIONS)
    }
}

/// The same nested layout under a tighter enclosing message cap.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TightNestedMessage(NestedMessage);

impl<'a> Decode<'a> for TightNestedMessage {
    const S_MIN: u64 = NestedMessage::S_MIN;
    const DEPTH: u32 = NestedMessage::DEPTH;
    const HEAP_RATIO: Option<u64> = NestedMessage::HEAP_RATIO;
    const RESERVATIONS: Option<u64> = NestedMessage::RESERVATIONS;

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        NestedMessage::decode(decoder).map(Self)
    }
}

impl Classified for TightNestedMessage {
    const SECRET: bool = false;
}

impl MessageType for TightNestedMessage {
    const MESSAGE: Message = TIGHT_MESSAGE;
}

impl Encode for TightNestedMessage {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.put(&self.0)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put(&self.0)
    }
}

/// Variable-length array of structures each carrying an extension list.
#[derive(Clone, Debug, PartialEq, Eq)]
struct HolderArray(Vec<Leaf>);

impl<'a> Decode<'a> for HolderArray {
    const S_MIN: u64 = 4;
    const DEPTH: u32 = 1 + Leaf::DEPTH;
    const HEAP_RATIO: Option<u64> = array_heap_ratio::<Leaf>();
    const RESERVATIONS: Option<u64> = array_reservations::<Leaf>();

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        decoder.array(&HOLDERS_CAP).map(Self)
    }
}

impl Classified for HolderArray {
    const SECRET: bool = false;
}

impl MessageType for HolderArray {
    const MESSAGE: Message = Message {
        name: "test.ipc.holder_array",
        cap: 32_772,
        budget: 327_720,
    };
}

impl Encode for HolderArray {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.array(&HOLDERS_CAP, &self.0)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put_array(&HOLDERS_CAP, &self.0)
    }
}

// ---- Existing per-list path (control, without aggregate caps) ----

#[derive(Clone, Debug, PartialEq, Eq)]
struct PerListExtension {
    tag: u32,
    critical: bool,
    value: Vec<u8>,
}

impl<'a> Decode<'a> for PerListExtension {
    const S_MIN: u64 = 12;
    const DEPTH: u32 = 1;
    const HEAP_RATIO: Option<u64> = Some(1);
    const RESERVATIONS: Option<u64> = Some(1);

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        Ok(Self {
            tag: decoder.read_u32()?,
            critical: decoder.read_bool("ipc.extension.critical")?,
            value: decoder.opaque_owned(&EXT_VALUE)?,
        })
    }
}

impl Classified for PerListExtension {
    const SECRET: bool = false;
}

impl Encode for PerListExtension {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.put(&self.tag)?;
        sizer.charge(Ok(4))?;
        sizer.opaque(&EXT_VALUE, self.value.len())
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put_u32(self.tag)?;
        encoder.put_bool(self.critical)?;
        encoder.put_opaque(&EXT_VALUE, &self.value)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PerListLeaf {
    ext: Vec<PerListExtension>,
}

impl<'a> Decode<'a> for PerListLeaf {
    const S_MIN: u64 = 4;
    const DEPTH: u32 = 2 + PerListExtension::DEPTH;
    const HEAP_RATIO: Option<u64> = array_heap_ratio::<PerListExtension>();
    const RESERVATIONS: Option<u64> = array_reservations::<PerListExtension>();

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        Ok(Self {
            ext: decoder.array(&EXT_LIST)?,
        })
    }
}

impl Classified for PerListLeaf {
    const SECRET: bool = false;
}

impl Encode for PerListLeaf {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.array(&EXT_LIST, &self.ext)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put_array(&EXT_LIST, &self.ext)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PerListBranch {
    left: PerListLeaf,
    right: PerListLeaf,
    ext: Vec<PerListExtension>,
}

impl<'a> Decode<'a> for PerListBranch {
    const S_MIN: u64 = 12;
    const DEPTH: u32 = 1 + PerListLeaf::DEPTH;
    const HEAP_RATIO: Option<u64> = PerListLeaf::HEAP_RATIO;
    const RESERVATIONS: Option<u64> = PerListLeaf::RESERVATIONS;

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        Ok(Self {
            left: PerListLeaf::decode(decoder)?,
            right: PerListLeaf::decode(decoder)?,
            ext: decoder.array(&EXT_LIST)?,
        })
    }
}

impl Classified for PerListBranch {
    const SECRET: bool = false;
}

impl Encode for PerListBranch {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.put(&self.left)?;
        sizer.put(&self.right)?;
        sizer.array(&EXT_LIST, &self.ext)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put(&self.left)?;
        encoder.put(&self.right)?;
        encoder.put_array(&EXT_LIST, &self.ext)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PerListNestedMessage {
    first: PerListBranch,
    second: PerListLeaf,
    ext: Vec<PerListExtension>,
}

impl<'a> Decode<'a> for PerListNestedMessage {
    const S_MIN: u64 = 20;
    const DEPTH: u32 = 1 + PerListBranch::DEPTH;
    const HEAP_RATIO: Option<u64> = PerListBranch::HEAP_RATIO;
    const RESERVATIONS: Option<u64> = PerListBranch::RESERVATIONS;

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        Ok(Self {
            first: PerListBranch::decode(decoder)?,
            second: PerListLeaf::decode(decoder)?,
            ext: decoder.array(&EXT_LIST)?,
        })
    }
}

impl Classified for PerListNestedMessage {
    const SECRET: bool = false;
}

impl MessageType for PerListNestedMessage {
    const MESSAGE: Message = NESTED_MESSAGE;
}

impl Encode for PerListNestedMessage {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.put(&self.first)?;
        sizer.put(&self.second)?;
        sizer.array(&EXT_LIST, &self.ext)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put(&self.first)?;
        encoder.put(&self.second)?;
        encoder.put_array(&EXT_LIST, &self.ext)
    }
}

// ---- Secret-bearing borrowed nested extension types ----

#[derive(Clone, Copy, Debug)]
struct SecretExtension<'a> {
    tag: BorrowedWord<'a>,
    critical: bool,
    value: BorrowedBytes<'a>,
}

impl<'a> Decode<'a> for SecretExtension<'a> {
    const S_MIN: u64 = 12;
    const DEPTH: u32 = 1;
    const HEAP_RATIO: Option<u64> = Some(0);
    const RESERVATIONS: Option<u64> = Some(0);

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        let tag = BorrowedWord::new(decoder.word()?);
        let critical = decoder.read_bool("ipc.extension.critical")?;
        let value = decoder.opaque_aggregate(&EXT_VALUE, &MSG_EXTENSION_BYTES)?;
        Ok(Self {
            tag,
            critical,
            value: BorrowedBytes::new(value),
        })
    }
}

impl Classified for SecretExtension<'_> {
    const SECRET: bool = true;
}

impl Encode for SecretExtension<'_> {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.charge(Ok(8))?;
        sizer.opaque_aggregate(&EXT_VALUE, self.value.reveal().len(), &MSG_EXTENSION_BYTES)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put_u32(self.tag.reveal_u32())?;
        encoder.put_bool(self.critical)?;
        encoder.put_opaque_aggregate(&EXT_VALUE, self.value.reveal(), &MSG_EXTENSION_BYTES)
    }
}

#[derive(Debug)]
struct SecretLeaf<'a> {
    ext: Vec<SecretExtension<'a>>,
}

impl<'a> Decode<'a> for SecretLeaf<'a> {
    const S_MIN: u64 = 4;
    const DEPTH: u32 = 2 + <SecretExtension<'a> as Decode<'a>>::DEPTH;
    const HEAP_RATIO: Option<u64> = array_heap_ratio::<SecretExtension<'a>>();
    const RESERVATIONS: Option<u64> = array_reservations::<SecretExtension<'a>>();

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        Ok(Self {
            ext: decoder.array_aggregate(&EXT_LIST, &MSG_EXTENSIONS)?,
        })
    }
}

impl Classified for SecretLeaf<'_> {
    const SECRET: bool = true;
}

impl Encode for SecretLeaf<'_> {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.array_aggregate(&EXT_LIST, &self.ext, &MSG_EXTENSIONS)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put_array_aggregate(&EXT_LIST, &self.ext, &MSG_EXTENSIONS)
    }
}

#[derive(Debug)]
struct SecretBranch<'a> {
    left: SecretLeaf<'a>,
    right: SecretLeaf<'a>,
    ext: Vec<SecretExtension<'a>>,
}

impl<'a> Decode<'a> for SecretBranch<'a> {
    const S_MIN: u64 = 12;
    const DEPTH: u32 = 1 + <SecretLeaf<'a> as Decode<'a>>::DEPTH;
    const HEAP_RATIO: Option<u64> = <SecretLeaf<'a> as Decode<'a>>::HEAP_RATIO;
    const RESERVATIONS: Option<u64> = <SecretLeaf<'a> as Decode<'a>>::RESERVATIONS;

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        Ok(Self {
            left: <SecretLeaf<'a> as Decode<'a>>::decode(decoder)?,
            right: <SecretLeaf<'a> as Decode<'a>>::decode(decoder)?,
            ext: decoder.array_aggregate(&EXT_LIST, &MSG_EXTENSIONS)?,
        })
    }
}

impl Classified for SecretBranch<'_> {
    const SECRET: bool = true;
}

impl Encode for SecretBranch<'_> {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.put(&self.left)?;
        sizer.put(&self.right)?;
        sizer.array_aggregate(&EXT_LIST, &self.ext, &MSG_EXTENSIONS)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put(&self.left)?;
        encoder.put(&self.right)?;
        encoder.put_array_aggregate(&EXT_LIST, &self.ext, &MSG_EXTENSIONS)
    }
}

#[derive(Debug)]
struct SecretNestedMessage<'a> {
    first: SecretBranch<'a>,
    second: SecretLeaf<'a>,
    ext: Vec<SecretExtension<'a>>,
}

impl<'a> Decode<'a> for SecretNestedMessage<'a> {
    const S_MIN: u64 = 20;
    const DEPTH: u32 = 1 + <SecretBranch<'a> as Decode<'a>>::DEPTH;
    const HEAP_RATIO: Option<u64> = <SecretBranch<'a> as Decode<'a>>::HEAP_RATIO;
    const RESERVATIONS: Option<u64> = <SecretBranch<'a> as Decode<'a>>::RESERVATIONS;

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        Ok(Self {
            first: <SecretBranch<'a> as Decode<'a>>::decode(decoder)?,
            second: <SecretLeaf<'a> as Decode<'a>>::decode(decoder)?,
            ext: decoder.array_aggregate(&EXT_LIST, &MSG_EXTENSIONS)?,
        })
    }
}

impl Classified for SecretNestedMessage<'_> {
    const SECRET: bool = true;
}

impl MessageType for SecretNestedMessage<'_> {
    const MESSAGE: Message = SECRET_NESTED_MESSAGE;
}

impl Encode for SecretNestedMessage<'_> {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.put(&self.first)?;
        sizer.put(&self.second)?;
        sizer.array_aggregate(&EXT_LIST, &self.ext, &MSG_EXTENSIONS)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put(&self.first)?;
        encoder.put(&self.second)?;
        encoder.put_array_aggregate(&EXT_LIST, &self.ext, &MSG_EXTENSIONS)
    }
}

// Compile-time profile checks matching generated codecs.
const _: () = assert!(size_of::<Extension>() <= INLINE_MAX);
const _: () = assert!(size_of::<NestedMessage>() <= INLINE_MAX);
const _: () = assert!(size_of::<SecretExtension<'static>>() <= INLINE_MAX);
const _: () = assert!(size_of::<SecretNestedMessage<'static>>() <= INLINE_MAX);
const _: () = assert!(proven::<NestedMessage>());
const _: () = assert!(proven::<TightNestedMessage>());
const _: () = assert!(proven::<HolderArray>());
const _: () = assert!(proven::<PerListNestedMessage>());
const _: () = assert!(proven::<SecretNestedMessage<'static>>());

// ---- Synthetic builders ----

fn make_ext(tag: u32, value_len: usize) -> Extension {
    Extension {
        tag,
        critical: false,
        value: vec![0xab; value_len],
    }
}

fn short_list(base_tag: u32, count: usize) -> Vec<Extension> {
    (0..count)
        .map(|index| make_ext(base_tag + u32::try_from(index).unwrap(), 1))
        .gather()
}

fn full_list(base_tag: u32, count: usize) -> Vec<Extension> {
    (0..count)
        .map(|index| make_ext(base_tag + u32::try_from(index).unwrap(), 1_024))
        .gather()
}

fn nested_from_lists(lists: [Vec<Extension>; 5]) -> NestedMessage {
    let [left, right, first, second, outer] = lists;
    NestedMessage {
        first: Branch {
            left: Leaf { ext: left },
            right: Leaf { ext: right },
            ext: first,
        },
        second: Leaf { ext: second },
        ext: outer,
    }
}

fn to_per_list(ext: &[Extension]) -> Vec<PerListExtension> {
    ext.iter()
        .map(|item| PerListExtension {
            tag: item.tag,
            critical: item.critical,
            value: item.value.clone(),
        })
        .gather()
}

fn per_list_from_nested(message: &NestedMessage) -> PerListNestedMessage {
    PerListNestedMessage {
        first: PerListBranch {
            left: PerListLeaf {
                ext: to_per_list(&message.first.left.ext),
            },
            right: PerListLeaf {
                ext: to_per_list(&message.first.right.ext),
            },
            ext: to_per_list(&message.first.ext),
        },
        second: PerListLeaf {
            ext: to_per_list(&message.second.ext),
        },
        ext: to_per_list(&message.ext),
    }
}

fn count_65_message() -> NestedMessage {
    nested_from_lists([
        short_list(1, 13),
        short_list(100, 13),
        short_list(200, 13),
        short_list(300, 13),
        short_list(400, 13),
    ])
}

fn count_64_message() -> NestedMessage {
    nested_from_lists([
        short_list(1, 13),
        short_list(100, 13),
        short_list(200, 13),
        short_list(300, 13),
        short_list(400, 12),
    ])
}

fn bytes_16385_message() -> NestedMessage {
    nested_from_lists([
        full_list(1, 4),
        full_list(100, 4),
        full_list(200, 4),
        full_list(300, 4),
        vec![make_ext(400, 1)],
    ])
}

fn bytes_16384_message() -> NestedMessage {
    nested_from_lists([
        full_list(1, 4),
        full_list(100, 4),
        full_list(200, 4),
        full_list(300, 4),
        vec![],
    ])
}

fn ext_slot_bytes(count: usize) -> u64 {
    u64::try_from(count * size_of::<Extension>()).unwrap()
}

fn secret_slot_bytes(count: usize) -> u64 {
    u64::try_from(count * size_of::<SecretExtension<'static>>()).unwrap()
}

/// Checks that `encode`, `encoded_len`, and `encode_into` (fresh and
/// pre-allocated) all refuse `value` with `expected` before allocating.
#[track_caller]
fn assert_encode_refuses_before_allocating<T: Encode + MessageType>(
    value: &T,
    kind: ErrorKind,
    name: &'static str,
    limit: u64,
) {
    let check = |error: Error| {
        assert_eq!(error.kind(), kind, "{error}");
        assert_eq!(error.name(), Some(name), "{error}");
        assert_eq!(error.limit_value(), Some(limit), "{error}");
        assert_eq!(error.offset(), None, "{error}");
        assert_eq!(error.extent(), None, "{error}");
    };
    check(encoded_len(value).unwrap_err());
    check(encode(value).unwrap_err());

    let mut fresh = Vec::new();
    check(encode_into(value, &mut fresh).unwrap_err());
    assert_eq!(fresh.capacity(), 0);
    assert_eq!(fresh, [] as [u8; 0]);

    let mut reused = vec![0xaa; 32];
    let before = (reused.as_ptr(), reused.capacity());
    check(encode_into(value, &mut reused).unwrap_err());
    assert_empty_in_place(&reused, before);
}

// ---- Acceptance and regression tests ----

#[test]
fn per_list_path_lacks_aggregate_extension_rejection() {
    let over_count = per_list_from_nested(&count_65_message());
    let count_wire = encode(&over_count).unwrap();
    let (decoded_count, count_seen) = traced::<PerListNestedMessage>(&count_wire);
    assert_eq!(decoded_count.unwrap(), over_count);
    // All 5 lists and all 65 item values were reserved on the per-list path.
    assert_eq!(count_seen.len(), 5 + 65);

    let over_bytes = per_list_from_nested(&bytes_16385_message());
    let bytes_wire = encode(&over_bytes).unwrap();
    let (decoded_bytes, bytes_seen) = traced::<PerListNestedMessage>(&bytes_wire);
    assert_eq!(decoded_bytes.unwrap(), over_bytes);
    // All 5 lists and all 17 item values (including the 1-byte fifth-list
    // value) were reserved on the per-list path.
    assert_eq!(bytes_seen.len(), 5 + 17);
}

#[test]
fn nested_extension_count_65_fails_before_reserving_fifth_list() {
    let message = count_65_message();
    let wire = encode(&per_list_from_nested(&message)).unwrap();
    assert_eq!(wire.len(), 5 * (4 + 13 * 16));

    let (result, seen) = traced::<NestedMessage>(&wire);
    let error = result.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::CapExceeded);
    assert_eq!(error.name(), Some("ipc.message.extensions"));
    assert_eq!(error.limit_value(), Some(64));
    assert_eq!(error.offset(), Some(4 * (4 + 13 * 16)));
    assert_eq!(error.extent(), None);

    // Exactly the first four lists (13 slots + 13 one-byte values each);
    // the offending fifth list was never reserved.
    let mut expected = Vec::new();
    for _ in 0..4 {
        expected.push(Reservation {
            bytes: ext_slot_bytes(13),
            name: "ipc.extension_list",
        });
        for _ in 0..13 {
            expected.push(Reservation {
                bytes: 1,
                name: "ipc.extension.value",
            });
        }
    }
    assert_eq!(seen, expected);
    assert_eq!(decode::<NestedMessage>(&wire).unwrap_err(), error);

    // Encoder symmetry: refuses before output allocation.
    assert_encode_refuses_before_allocating(
        &message,
        ErrorKind::CapExceeded,
        "ipc.message.extensions",
        64,
    );
}

#[test]
fn nested_extension_bytes_16385_fails_before_reserving_offending_value() {
    let message = bytes_16385_message();
    let wire = encode(&per_list_from_nested(&message)).unwrap();
    // 4 lists × (4 + 4 × 1,036) + 5th list (4 + 4 + 4 + 4 + 4) = 16,612 bytes.
    assert_eq!(wire.len(), 16_612);

    let (result, seen) = traced::<NestedMessage>(&wire);
    let error = result.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::CapExceeded);
    assert_eq!(error.name(), Some("ipc.message.extension_bytes"));
    assert_eq!(error.limit_value(), Some(16_384));
    // 5th list starts at 16,592; count (4) + tag (4) + critical (4) = 16,604.
    assert_eq!(error.offset(), Some(16_604));
    assert_eq!(error.extent(), None);

    // First four lists (4 slots + 4 × 1,024-byte values each), then the
    // valid 1-element slot vector for the fifth list (count 17 <= 64), and
    // NO reservation for the offending 1-byte value.
    let mut expected = Vec::new();
    for _ in 0..4 {
        expected.push(Reservation {
            bytes: ext_slot_bytes(4),
            name: "ipc.extension_list",
        });
        for _ in 0..4 {
            expected.push(Reservation {
                bytes: 1_024,
                name: "ipc.extension.value",
            });
        }
    }
    expected.push(Reservation {
        bytes: ext_slot_bytes(1),
        name: "ipc.extension_list",
    });
    assert_eq!(seen, expected);
    assert_eq!(decode::<NestedMessage>(&wire).unwrap_err(), error);

    // Encoder symmetry: refuses before output allocation.
    assert_encode_refuses_before_allocating(
        &message,
        ErrorKind::CapExceeded,
        "ipc.message.extension_bytes",
        16_384,
    );
}

#[test]
fn nested_extension_exact_boundaries_64_and_16384_succeed_when_frame_permits() {
    // Exactly 64 items across 5 lists (13 + 13 + 13 + 13 + 12).
    let at_64 = count_64_message();
    let wire_64 = encode(&at_64).unwrap();
    let len_64 = u64::try_from(wire_64.len()).unwrap();
    assert_eq!(encoded_len(&at_64), Ok(len_64));
    assert_eq!(decode::<NestedMessage>(&wire_64).unwrap(), at_64);

    // Exactly 64 items with an empty fifth list (16 + 16 + 16 + 16 + 0).
    let at_64_empty_tail = nested_from_lists([
        short_list(1, 16),
        short_list(100, 16),
        short_list(200, 16),
        short_list(300, 16),
        vec![],
    ]);
    let wire_64_tail = encode(&at_64_empty_tail).unwrap();
    assert_eq!(
        decode::<NestedMessage>(&wire_64_tail).unwrap(),
        at_64_empty_tail
    );

    // Exactly 16,384 value bytes across 4 lists (4 × 4 × 1,024 + empty 5th).
    let at_16384 = bytes_16384_message();
    let wire_16384 = encode(&at_16384).unwrap();
    assert_eq!(wire_16384.len(), 16_596);
    assert_eq!(decode::<NestedMessage>(&wire_16384).unwrap(), at_16384);

    // Exactly 16,384 value bytes plus a fifth list with a 0-byte value item.
    let at_16384_zero_val = nested_from_lists([
        full_list(1, 4),
        full_list(100, 4),
        full_list(200, 4),
        full_list(300, 4),
        vec![make_ext(400, 0)],
    ]);
    let wire_16384_zero = encode(&at_16384_zero_val).unwrap();
    assert_eq!(
        decode::<NestedMessage>(&wire_16384_zero).unwrap(),
        at_16384_zero_val
    );

    // When the enclosing frame cap (16,588) does not permit 16,596 bytes,
    // MessageTooLarge rejects before any reservation or output allocation.
    let (tight_decoded, tight_seen) = traced::<TightNestedMessage>(&wire_16384);
    let error = tight_decoded.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::MessageTooLarge);
    assert_eq!(error.name(), Some("test.ipc.tight_nested"));
    assert_eq!(error.limit_value(), Some(16_588));
    assert_eq!(tight_seen, []);
    let tight = TightNestedMessage(at_16384);
    assert_eq!(encoded_len(&tight), Ok(16_596));
    let mut fresh = Vec::new();
    let enc_err = encode_into(&tight, &mut fresh).unwrap_err();
    assert_eq!(enc_err.kind(), ErrorKind::MessageTooLarge);
    assert_eq!(enc_err.name(), Some("test.ipc.tight_nested"));
    assert_eq!(enc_err.limit_value(), Some(16_588));
    assert_eq!(fresh.capacity(), 0);
}

#[test]
fn secret_nested_extensions_redact_aggregate_errors_and_never_reserve_offender() {
    // Count 65 on secret-bearing message: redacted CapExceeded, 5th list
    // never reserved, no value buffers ever reserved.
    let count_wire = encode(&per_list_from_nested(&count_65_message())).unwrap();
    let (result, seen) = traced::<SecretNestedMessage<'_>>(&count_wire);
    let error = result.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::CapExceeded);
    assert_eq!(error.name(), Some("ipc.message.extensions"));
    assert_eq!(error.limit_value(), Some(64));
    assert_eq!((error.offset(), error.extent()), (None, None));
    assert_eq!(
        error.text(),
        "cap exceeded: ipc.message.extensions, limit 64"
    );
    assert_eq!(
        format!("{error:?}"),
        "Error { kind: CapExceeded, name: Some(\"ipc.message.extensions\"), limit: Some(64), position: None }"
    );
    assert_eq!(
        seen,
        [Reservation {
            bytes: secret_slot_bytes(13),
            name: "ipc.extension_list",
        }; 4]
    );
    assert_eq!(
        decode::<SecretNestedMessage<'_>>(&count_wire).unwrap_err(),
        error
    );

    // Byte 16,385 on secret-bearing message: redacted CapExceeded, values
    // are borrowed so only the five list slot vectors were reserved.
    let bytes_wire = encode(&per_list_from_nested(&bytes_16385_message())).unwrap();
    let (result, seen) = traced::<SecretNestedMessage<'_>>(&bytes_wire);
    let error = result.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::CapExceeded);
    assert_eq!(error.name(), Some("ipc.message.extension_bytes"));
    assert_eq!(error.limit_value(), Some(16_384));
    assert_eq!((error.offset(), error.extent()), (None, None));
    assert_eq!(
        error.text(),
        "cap exceeded: ipc.message.extension_bytes, limit 16384"
    );
    assert_eq!(
        seen,
        [
            Reservation {
                bytes: secret_slot_bytes(4),
                name: "ipc.extension_list",
            },
            Reservation {
                bytes: secret_slot_bytes(4),
                name: "ipc.extension_list",
            },
            Reservation {
                bytes: secret_slot_bytes(4),
                name: "ipc.extension_list",
            },
            Reservation {
                bytes: secret_slot_bytes(4),
                name: "ipc.extension_list",
            },
            Reservation {
                bytes: secret_slot_bytes(1),
                name: "ipc.extension_list",
            },
        ]
    );
    assert_eq!(
        decode::<SecretNestedMessage<'_>>(&bytes_wire).unwrap_err(),
        error
    );

    // Exact boundaries 64 and 16,384 decode and re-encode via encode_into.
    for valid_wire in [
        encode(&count_64_message()).unwrap(),
        encode(&bytes_16384_message()).unwrap(),
    ] {
        let decoded = decode::<SecretNestedMessage<'_>>(&valid_wire).unwrap();
        assert_eq!(encoded(&decoded).unwrap(), valid_wire);
    }
}

#[test]
fn aggregate_counters_are_fresh_per_message() {
    let msg_64 = count_64_message();
    let wire_64 = encode(&msg_64).unwrap();
    let msg_16384 = bytes_16384_message();
    let wire_16384 = encode(&msg_16384).unwrap();
    let wire_65 = encode(&per_list_from_nested(&count_65_message())).unwrap();

    // Back-to-back decodes at the exact cap both succeed, including after
    // a failed decode.
    assert_eq!(decode::<NestedMessage>(&wire_64).unwrap(), msg_64);
    assert_eq!(decode::<NestedMessage>(&wire_64).unwrap(), msg_64);
    assert_eq!(
        decode::<NestedMessage>(&wire_65).unwrap_err().kind(),
        ErrorKind::CapExceeded
    );
    assert_eq!(decode::<NestedMessage>(&wire_64).unwrap(), msg_64);
    assert_eq!(decode::<NestedMessage>(&wire_16384).unwrap(), msg_16384);
    assert_eq!(decode::<NestedMessage>(&wire_16384).unwrap(), msg_16384);

    // Back-to-back encodes reusing the same caller buffer both succeed.
    let mut out = Vec::new();
    encode_into(&msg_64, &mut out).unwrap();
    assert_eq!(out, wire_64);
    encode_into(&msg_64, &mut out).unwrap();
    assert_eq!(out, wire_64);

    let mut big_out = Vec::new();
    encode_into(&msg_16384, &mut big_out).unwrap();
    assert_eq!(big_out, wire_16384);
    encode_into(&msg_16384, &mut big_out).unwrap();
    assert_eq!(big_out, wire_16384);
}

#[test]
fn nested_array_of_extension_lists_shares_counters_and_checks_before_budget() {
    // Five holders of 13 items inside an enclosing variable-length array:
    // counters must not reset per element, and aggregate CapExceeded wins
    // even when remaining memory budget is 0 for the fifth list.
    let holders = HolderArray(vec![
        Leaf {
            ext: short_list(1, 13),
        },
        Leaf {
            ext: short_list(100, 13),
        },
        Leaf {
            ext: short_list(200, 13),
        },
        Leaf {
            ext: short_list(300, 13),
        },
        Leaf {
            ext: short_list(400, 13),
        },
    ]);
    assert_encode_refuses_before_allocating(
        &holders,
        ErrorKind::CapExceeded,
        "ipc.message.extensions",
        64,
    );

    // Build the wire bytes: outer count 5 + 5 × 212-byte lists.
    let mut wire = vec![0, 0, 0, 5];
    let list_bytes = encode(&per_list_from_nested(&count_65_message())).unwrap();
    wire.append_all(list_bytes);

    // Budget exact for outer 5 Leaf slots + first 4 lists (no room for 5th).
    let outer_slots = u64::try_from(5 * size_of::<Leaf>()).unwrap();
    let exact_four = outer_slots + 4 * (ext_slot_bytes(13) + 13);
    let (result, seen) = traced_with_budget::<HolderArray>(&wire, exact_four);
    let error = result.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::CapExceeded);
    assert_eq!(error.name(), Some("ipc.message.extensions"));
    assert_eq!(error.limit_value(), Some(64));
    assert_eq!(error.offset(), Some(4 + 4 * 212));
    // 1 outer holder array + 4 × (1 list + 13 values) = 57 reservations.
    assert_eq!(seen.len(), 1 + 4 * 14);
}

#[test]
fn decode_traced_lowered_budget_never_masks_aggregate_refusal_on_fifth_value() {
    let wire = encode(&per_list_from_nested(&bytes_16385_message())).unwrap();
    // Exact budget for the first 4 lists + 5th list's 1 slot (0 bytes left
    // for the 1-byte offending value). Aggregate CapExceeded must win over
    // BudgetExceeded and make no reservation for the value.
    let exact_before_value = 4 * (ext_slot_bytes(4) + 4 * 1_024) + ext_slot_bytes(1);
    let mut seen = Vec::new();
    let error = decode_traced::<NestedMessage>(&wire, exact_before_value, &mut |reservation| {
        seen.push(reservation);
    })
    .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::CapExceeded);
    assert_eq!(error.name(), Some("ipc.message.extension_bytes"));
    assert_eq!(error.limit_value(), Some(16_384));
    assert_eq!(error.offset(), Some(16_604));
    assert_eq!(seen.len(), 4 * 5 + 1);
}

#[test]
fn secret_nested_extensions_refuse_over_aggregate_on_encode_into() {
    const TAG_WORD: [u8; 4] = [0, 0, 0, 1];
    const ONE_BYTE: [u8; 1] = [0xab];
    const FULL_VALUE: [u8; 1_024] = [0xcd; 1_024];

    fn secret_list(count: usize, value: &[u8]) -> Vec<SecretExtension<'_>> {
        (0..count)
            .map(|_| SecretExtension {
                tag: BorrowedWord::new(&TAG_WORD),
                critical: false,
                value: BorrowedBytes::new(value),
            })
            .gather()
    }

    fn secret_nested(lists: [Vec<SecretExtension<'_>>; 5]) -> SecretNestedMessage<'_> {
        let [left, right, first, second, outer] = lists;
        SecretNestedMessage {
            first: SecretBranch {
                left: SecretLeaf { ext: left },
                right: SecretLeaf { ext: right },
                ext: first,
            },
            second: SecretLeaf { ext: second },
            ext: outer,
        }
    }

    let over_count = secret_nested([
        secret_list(13, &ONE_BYTE),
        secret_list(13, &ONE_BYTE),
        secret_list(13, &ONE_BYTE),
        secret_list(13, &ONE_BYTE),
        secret_list(13, &ONE_BYTE),
    ]);
    let over_bytes = secret_nested([
        secret_list(4, &FULL_VALUE),
        secret_list(4, &FULL_VALUE),
        secret_list(4, &FULL_VALUE),
        secret_list(4, &FULL_VALUE),
        secret_list(1, &ONE_BYTE),
    ]);

    for (value, name, limit) in [
        (&over_count, "ipc.message.extensions", 64_u64),
        (&over_bytes, "ipc.message.extension_bytes", 16_384_u64),
    ] {
        let check = |error: Error| {
            assert_eq!(error.kind(), ErrorKind::CapExceeded);
            assert_eq!(error.name(), Some(name));
            assert_eq!(error.limit_value(), Some(limit));
            assert_eq!((error.offset(), error.extent()), (None, None));
        };
        check(encoded_len(value).unwrap_err());
        let mut fresh = Vec::new();
        check(encode_into(value, &mut fresh).unwrap_err());
        assert_eq!(fresh.capacity(), 0);
        let mut reused = vec![0xaa; 32];
        let before = (reused.as_ptr(), reused.capacity());
        check(encode_into(value, &mut reused).unwrap_err());
        assert_empty_in_place(&reused, before);
    }
}

// ---- Unpadded aggregate byte-count types ----

const UNPADDED_ITEM: Cap = Cap {
    name: "test.unpadded.item",
    bound: Some(8),
    bytes: 8,
};

const UNPADDED_LIST: Cap = Cap {
    name: "test.unpadded.list",
    bound: Some(4),
    bytes: 64,
};

const UNPADDED_BYTES: AggregateCap = AggregateCap {
    name: "test.unpadded.bytes",
    limit: 6,
};

const UNPADDED_MESSAGE: Message = Message {
    name: "test.unpadded",
    cap: 64,
    budget: 1_024,
};

#[derive(Debug, PartialEq, Eq)]
struct UnpaddedBorrowed<'a>(&'a [u8]);

impl<'a> Decode<'a> for UnpaddedBorrowed<'a> {
    const S_MIN: u64 = 4;
    const DEPTH: u32 = 0;
    const HEAP_RATIO: Option<u64> = Some(0);
    const RESERVATIONS: Option<u64> = Some(0);

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        decoder
            .opaque_aggregate(&UNPADDED_ITEM, &UNPADDED_BYTES)
            .map(Self)
    }
}

impl Classified for UnpaddedBorrowed<'_> {
    const SECRET: bool = false;
}

impl Encode for UnpaddedBorrowed<'_> {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.opaque_aggregate(&UNPADDED_ITEM, self.0.len(), &UNPADDED_BYTES)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put_opaque_aggregate(&UNPADDED_ITEM, self.0, &UNPADDED_BYTES)
    }
}

#[derive(Debug, PartialEq, Eq)]
struct UnpaddedOwned(Vec<u8>);

impl<'a> Decode<'a> for UnpaddedOwned {
    const S_MIN: u64 = 4;
    const DEPTH: u32 = 0;
    const HEAP_RATIO: Option<u64> = Some(1);
    const RESERVATIONS: Option<u64> = Some(1);

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        decoder
            .opaque_owned_aggregate(&UNPADDED_ITEM, &UNPADDED_BYTES)
            .map(Self)
    }
}

impl Classified for UnpaddedOwned {
    const SECRET: bool = false;
}

#[derive(Debug, PartialEq, Eq)]
struct UnpaddedList<T>(Vec<T>);

impl<'a, T: Decode<'a>> Decode<'a> for UnpaddedList<T> {
    const S_MIN: u64 = 4;
    const DEPTH: u32 = 1 + T::DEPTH;
    const HEAP_RATIO: Option<u64> = array_heap_ratio::<T>();
    const RESERVATIONS: Option<u64> = array_reservations::<T>();

    fn decode(decoder: &mut Decoder<'a, '_>) -> Result<Self, Error> {
        decoder.array(&UNPADDED_LIST).map(Self)
    }
}

impl<T: Classified> Classified for UnpaddedList<T> {
    const SECRET: bool = T::SECRET;
}

impl<T: Classified> MessageType for UnpaddedList<T> {
    const MESSAGE: Message = UNPADDED_MESSAGE;
}

impl<T: Encode> Encode for UnpaddedList<T> {
    fn size(&self, sizer: &Sizer) -> Result<(), Error> {
        sizer.array(&UNPADDED_LIST, &self.0)
    }

    fn encode(&self, encoder: &mut Encoder<'_, Self>) -> Result<(), Error> {
        encoder.put_array(&UNPADDED_LIST, &self.0)
    }
}

const _: () = assert!(proven::<UnpaddedList<UnpaddedBorrowed<'static>>>());
const _: () = assert!(proven::<UnpaddedList<UnpaddedOwned>>());

#[test]
fn opaque_aggregate_counts_unpadded_data_bytes_not_padding() {
    // Two 3-byte values total 6 data bytes (8 padded bytes): must pass
    // under limit 6 on encoded_len, encode, opaque_aggregate and
    // opaque_owned_aggregate.
    let exact = UnpaddedList(vec![UnpaddedBorrowed(b"abc"), UnpaddedBorrowed(b"def")]);
    assert_eq!(encoded_len(&exact), Ok(20));
    let wire = encode(&exact).unwrap();
    let expected_wire = hex("00000002 00000003 61626300 00000003 64656600");
    assert_eq!(wire, expected_wire);
    let borrowed = decode::<UnpaddedList<UnpaddedBorrowed<'_>>>(&wire).unwrap();
    assert_eq!(borrowed, exact);
    let owned = decode::<UnpaddedList<UnpaddedOwned>>(&wire).unwrap();
    assert_eq!(owned.0.len(), 2);
    assert_eq!(owned.0[0].0, *b"abc");
    assert_eq!(owned.0[1].0, *b"def");

    // A third 1-byte value pushes data bytes to 7 > 6 and fails with
    // CapExceeded on encode and both decode paths without reserving it.
    let over = UnpaddedList(vec![
        UnpaddedBorrowed(b"abc"),
        UnpaddedBorrowed(b"def"),
        UnpaddedBorrowed(b"g"),
    ]);
    assert_encode_refuses_before_allocating(
        &over,
        ErrorKind::CapExceeded,
        "test.unpadded.bytes",
        6,
    );
    let over_hex = "00000003 00000003 61626300 00000003 64656600 00000001 67000000";
    let over_wire = hex(over_hex);

    let borrowed_res = decode::<UnpaddedList<UnpaddedBorrowed<'_>>>(&over_wire);
    let borrowed_err = borrowed_res.unwrap_err();
    assert_eq!(borrowed_err.kind(), ErrorKind::CapExceeded);
    assert_eq!(borrowed_err.name(), Some("test.unpadded.bytes"));
    assert_eq!(borrowed_err.limit_value(), Some(6));
    assert_eq!(borrowed_err.offset(), Some(20));

    let (owned_res, seen) = traced::<UnpaddedList<UnpaddedOwned>>(&over_wire);
    let owned_err = owned_res.unwrap_err();
    assert_eq!(owned_err.kind(), ErrorKind::CapExceeded);
    assert_eq!(owned_err.name(), Some("test.unpadded.bytes"));
    assert_eq!(owned_err.limit_value(), Some(6));
    assert_eq!(owned_err.offset(), Some(20));
    assert_eq!(
        decode::<UnpaddedList<UnpaddedOwned>>(&over_wire).unwrap_err(),
        owned_err
    );
    let slots = u64::try_from(3 * size_of::<UnpaddedOwned>()).unwrap();
    let expected_seen = [
        Reservation {
            bytes: slots,
            name: "test.unpadded.list",
        },
        Reservation {
            bytes: 3,
            name: "test.unpadded.item",
        },
        Reservation {
            bytes: 3,
            name: "test.unpadded.item",
        },
    ];
    assert_eq!(seen, expected_seen);
}
