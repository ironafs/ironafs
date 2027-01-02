// SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `Rpc` error's text is a fixed vocabulary (seams and scheduling
//! specification, 5.6, point 11 (c)), and says which side of a send it is.

use alloc::string::ToString;

use super::{
    AddrFamily, EndpointGeneration, NoReplyCause, NotSentCause, ReplyEvidence, RpcError,
    SecurityFailure, SecurityLevel,
};

const VIA: ReplyEvidence = ReplyEvidence {
    family: AddrFamily::V6,
    local_generation: EndpointGeneration(1),
    epoch: 2,
    conn_id: 3,
    call_number: 4,
    security_index: 0,
    security_level: SecurityLevel::None,
    received: None,
};

// Each cause row supplies its representative and its match arm.
macro_rules! table {
    (not_sent { $($sent:ident $(($sent_value:expr) as $sent_pattern:tt)? => $sent_text:literal,)* }
     no_reply { $($reply:ident $(($reply_value:expr) as $reply_pattern:tt)? => $reply_text:literal,)* }
     aborted { $code:literal => $abort_text:literal }) => {
        const ALL: &[RpcError] = &[
            $(RpcError::NotSent(NotSentCause::$sent $(($sent_value))?),)*
            $(RpcError::NoReply(NoReplyCause::$reply $(($reply_value))?),)*
            RpcError::Aborted { code: $code, via: VIA },
        ];

        fn expected_message(error: RpcError) -> &'static str {
            match error {
                $(RpcError::NotSent(NotSentCause::$sent $($sent_pattern)?) => $sent_text,)*
                $(RpcError::NoReply(NoReplyCause::$reply $($reply_pattern)?) => $reply_text,)*
                RpcError::Aborted { .. } => $abort_text,
            }
        }
    };
}

table! {
    not_sent {
        Deadline => "not sent: deadline",
        SocketGap => "not sent: socket gap",
        Cancelled => "not sent: cancelled",
        Admission => "not sent: admission",
        Resource => "not sent: local resource",
        Closed => "not sent: closed",
        ClockFailed => "not sent: clock failed",
        Security(SecurityFailure::new()) as (_) => "not sent: security",
        ProtocolViolation => "not sent: protocol violation",
    }
    no_reply {
        Deadline => "no reply: deadline",
        Cancelled => "no reply: cancelled",
        PeerLost => "no reply: peer lost",
        NetworkChanged => "no reply: network changed",
        Closed => "no reply: closed",
        ClockFailed => "no reply: clock failed",
        ReplyTooLarge => "no reply: reply too large",
        Resource => "no reply: local resource",
        Security(SecurityFailure::new()) as (_) => "no reply: security",
        ProtocolViolation => "no reply: protocol violation",
    }
    aborted { -1 => "aborted with code -1" }
}

#[test]
fn rpc_error_messages_name_the_side_of_the_send() {
    for &error in ALL {
        assert_eq!(error.to_string(), expected_message(error), "{error:?}");
    }
}

#[test]
fn rpc_error_messages_are_lowercase_without_a_trailing_period() {
    for error in ALL {
        let message = error.to_string();
        assert!(!message.is_empty(), "{error:?}");
        assert_eq!(message, message.to_lowercase(), "{error:?}");
        assert!(!message.ends_with('.'), "{error:?}");
    }
}

#[test]
fn rpc_error_messages_are_distinct() {
    for (index, error) in ALL.iter().enumerate() {
        for other in ALL.iter().skip(index + 1) {
            assert_ne!(error.to_string(), other.to_string(), "{error:?} {other:?}");
        }
    }
}
