<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Events: catalogue, redaction, limits and sink encodings

Status: draft (2026-11-21). Raised in issue #94.

Kind: protocol. Class: S. The encodings are bytes sent to receivers
IronAFS does not control (journald, a syslog receiver), and redaction is
the guard that keeps tokens and keys out of logs ([README](README.md),
"Review class per kind"; [docs/workflow.md](../workflow.md) §1). The
catalogue and the encoded fields are also a public contract that
operators parse (class P), which class S covers.

Sections keep their numbers once the specification is reviewed. Labels
follow [README](README.md), "Labelling claims". Source ids (J1, R1 and so
on) are in section 12.

## 1. What this implements

ADR 0004, O1, points 1 to 3 (**Working**):

> 1. A pure crate, `ironafs-events`, with no dependencies, owns a numbered
>    event catalogue.
> 2. Each event has: an id, a name, a severity, an audience (admin,
>    operational, audit or debug), a subsystem, typed fields each with a data
>    class, a message template, its meaning, its remedy, and the producer
>    roles allowed to emit it.
> 3. Every component emits catalogue events. None writes free-form strings to
>    a log.

ADR 0004, O1, point 4 (**Working**), carried out in part (2, point 2):

> 4. `cargo xtask events` generates, from the one catalogue: [...]

ADR 0004, O2, point 6 (**Firm**):

> 6. The catalogue has its own version. Ids fit in 16 bits and event versions
>    in 8 bits, so they map directly to Windows events (Context 2). [...]

ADR 0004, O3, points 2 and 3 (**Working**), the parts this crate carries:

> 2. [...] It checks that the event id is allowed for that role. It
>    then applies redaction and rate limiting in one place.
> 3. Ingestion never blocks the sender. It is bounded. Records it cannot
>    accept are counted and reported as a loss marker.

ADR 0004, O4, points 2, 4 and 5 (**Working**):

> 2. A direct write uses the same generated id, validation and redaction, and
>    carries a "direct" flag.
> 4. A direct writer that cannot reach the daemon's redaction policy or
>    reference service (O6) omits the affected field.
> 5. A direct write is never an audit event (O9).

ADR 0004, O5, points 1 to 4 (**Firm**):

> 1. Secret types (tokens, keys, session keys, Kerberos tickets) cannot
>    become event fields. The type system refuses them, and formatting a
>    secret type prints a redaction marker.
> 2. Credentials, keys and file contents are excluded from every log, debug
>    capture, call trace, state dump and support bundle, at every redaction
>    setting.
> 3. Text supplied by a server is never placed in an event payload as it
>    arrived.
> 4. No setting, policy or debug level relaxes points 1 to 3.

ADR 0004, O6, points 1 and 5 (**Working**), the parts this crate carries:

> 1. Routine logs omit paths, file names, native file ids and volume numbers.
>    User ids appear only in audit events.
> 5. Native identifiers may appear in: catalogued audit fields; scoped,
>    audited captures (O7); and routine logs under an administrator-locked
>    policy whose changes are audited.

ADR 0004, O7, points 1 to 3 (**Working**):

> 1. State changes are logged once: [...] Failures in between are counted and
>    summarised per window.
> 2. A per-subsystem limit is the last guard. Sampling is used only for debug
>    events.
> 3. A sink never blocks the daemon. A stalled OS logger costs counted drops.

ADR 0004, part 3, Context 2, and O8, points 1, 3 and 4 (**Working**), the
encoding and provider-identity parts:

> 1. **Linux:** journald's native protocol over its Unix socket, written by
>    our own code `[DES-043]`, with a journal catalogue. RFC 5424 syslog is
>    the fallback.
> 3. **Windows:** a manifest-based Event Log and ETW provider with Admin,
>    Operational, Audit and Analytic channels. [...]
> 4. **Syslog structured data.** Until a Private Enterprise Number is
>    assigned `[DES-045]`, the client puts the catalogue event id in the
>    RFC 5424 `MSGID` and emits no private structured data. [...]

ADR 0004, O9, points 1 to 4 (**Firm**):

> 1. Audit is a separate stream with its own ids. Only the daemon emits it,
>    and only for operations the daemon observes itself.
> 2. No other component can cause an audit event to be written by sending
>    one. The producer-role check (O3) refuses it, and a direct write (O4)
>    is never audit.
> 3. Each audit event carries a correlation id, the host, the local user (uid
>    or SID), the AFS principal, the outcome and a sequence number.
> 4. Audit is never dropped silently. When audit events are lost a gap
>    event says so: with the exact sequence ranges where sequences were
>    assigned (O10, points 1, 4 and 8), each marked as a known loss or,
>    where a sink may have received it, an uncertain outcome, and as a
>    possible-loss interval of unknown
>    count for events never admitted before a crash (O10, point 9).

Weakening O9, point 3, requires a superseding ADR.

ADR 0004, O38, point 4 (**Firm**):

> 4. **Frozen from the first public release:** `/afs` as the Unix default,
>    the MSI upgrade-family identity, the event id namespace (O2), and the
>    assigned ETW provider GUID.

ADR 0004, O11, points 1 and 6 (**Working**), the value types:

> 1. Metrics are counters and fixed-bucket histograms with bounded labels,
>    never per user or per path. [...]
> 6. Health is healthy, degraded with reasons, or failed. [...]

ADR 0004, C4, point 1 (**Working**), the table row:

> | `ironafs-events` | the event catalogue, redaction, rate limiting, metrics and health (O1 to O8, O11) |

ADR 0005, point 1.7 (**Working**), the part that falls to the encoder:

> Fitting an event to the cap is the encoder's (`ironafs-events`): a
> truncated field is marked, the event's identity and required fields
> are kept, and the loss is counted (O7, point 3). If the identity and
> required fields alone, encoded, exceed the cap, the event is **not
> delivered**, and its caller treats it as a loss, never as sent:
> - a diagnostic event with its own catalogue id (O2, point 1), "event
>   dropped: over the size limit", carrying the dropped event's id [...]

and the two caps it names, `SYSLOG_FALLBACK_MAX` = 480 octets and
`JOURNALD_MAX_DATAGRAM` = 16 KiB.

Section 9 shows where each is kept and which test fails if it is broken.

## 2. Scope

1. **Covered:** the catalogue's types and its first entries (5.1); field
   values, data classes, the refusal of secret types, and the bounded
   typed audit envelope (5.2);
   server-supplied text reduced to a derived value (5.3); redaction
   (5.4); building an event, the producer-role and direct-write checks,
   and a direct write's fallback omissions (5.5); rate limiting and
   loss counters (5.6); metrics value types and health (5.7); the
   journald native-protocol encoding (5.8); the RFC 5424 encoding (5.9);
   fitting an encoding to its cap, marking truncation, and qualifying a
   cap (5.10).
2. **Not covered yet, and where it goes:**
   - `cargo xtask events` and its generated outputs (O1, point 4; O2,
     point 7): the catalogue is written by hand in
     `crates/ironafs-events/src/catalogue/entries.rs` until the
     generator exists (issue #94, part (a)). The generator then writes
     that file and checks it in (coding standards rule 20);
   - the Windows Event Log / ETW template mapping and the macOS unified
     logging mapping of the six audit envelope fields (O8, points 2 and
     3; O2, point 2 freezes the Windows mapping at first release): owed
     in issue #94 (parts (a) and (d));
   - the sinks' transport (the datagram writes, the journal socket's
     absence, stalls): `ironafs-os` (ADR 0005, point 1.7; issue #94,
     part (d));
   - the audit stream's events beyond the gap event, the checkpoint and
     intents, and splitting a gap event whose ranges do not fit (ADR
     0005, point 1.7): the audit specification (issue #94 names the
     audit issue that owns it);
   - opaque references: computing the HMAC is the daemon's (O6, point
     2); this crate carries the 32-byte result only;
   - the Prometheus text file and its publication (O11, points 2 and 3),
     and systemd notification (O11, point 6): later parts of issue #94;
   - debug sampling (O7, point 2), run-time levels (O7, point 4) and
     captures (O7, points 5 and 6): not in this part.

## 3. The design in short

1. The catalogue is a static table of event definitions. Each names its
   stream (diagnostic or audit), id, version, name, severity, audience,
   subsystem, fields, template, meaning, remedy and producer roles.
2. Event definitions exist only in the catalogue: no other crate can
   build one. A field value can be built only from a closed list of
   types, through a sealed trait. Secret types are not on the list, and
   no type outside this crate can be added to it, so the compiler refuses
   a secret as a field. Static text is only ever one of its field's
   catalogue choices.
3. Server-supplied text is held only as `ServerText`, which keeps none of
   the bytes that arrived: only how many, counted up to 256, and whether
   more did. It renders only as that derived value.
4. Each field has a data class. Redaction looks only at the class and the
   policy: identifiers are omitted unless an administrator-locked policy
   reveals them. No policy changes server text's derived value. A direct
   write that cannot reach the daemon's policy or reference service omits
   every field of the class it cannot redact.
5. The rate limiter keeps one bucket per subsystem and takes the instant
   as an argument. Every event it refuses is counted. Audit is never
   rate limited.
6. Each encoder measures a complete message before it allocates it,
   checks the size against its cap, and fits it by truncating server text
   and then dropping optional fields, marking the truncation. If the event's identity and required
   fields alone do not fit, it returns `OverSizeLimit`, and the caller
   sends the catalogue's "over the size limit" event instead, through the
   same encoder and delivered as the refused event was, naming a refused
   audit event by its sequence. A cap lower than the sink's own is
   refused unless every such replacement and an audit gap fit it.

## 4. Terms

- **Event definition:** one catalogue entry (5.1).
- **Stream:** diagnostic or audit. Each stream owns a disjoint 16-bit id
  range (`1..=32,767` diagnostic, `32,768..=65,535` audit), so every
  entry has a globally unique `(id, version)` under one Windows provider,
  while `Stream` stays the routing discriminant.
- **Audit envelope:** the bounded, typed common fields every audit event
  carries outside its up to 8 payload fields: correlation id, host, local
  user (uid, SID, or the daemon-only actor), AFS principal (named,
  marked unusable, or explicitly absent), outcome and sequence number
  (ADR 0004, O9, point 3).
- **Producer role:** the kind of component that emits an event: the
  daemon, an adapter (the FUSE or FSKit layer), the SMB front end, a
  Windows helper, the `afs` CLI, or the login service.
- **Data class:** what a field's value may reveal, and so how redaction
  treats it (5.4).
- **Direct write:** an event a component writes to the OS log itself
  because the daemon could not take it (ADR 0004, O4).
- **Cap:** the largest complete encoded message a sink accepts, after
  escaping and framing.
- **Identity of an event:** its stream, id, version and name.

## 5. Specification

### 5.1 The catalogue

1. Each event definition has: a stream; an id, unsigned 16-bit, unique
   across the entire catalogue and within its stream's reserved disjoint
   range (`DIAGNOSTIC_ID_MIN` = 1 to `DIAGNOSTIC_ID_MAX` = 32,767 for
   diagnostic; `AUDIT_ID_MIN` = 32,768 to `AUDIT_ID_MAX` = 65,535 for
   audit; id 0 is reserved and never assigned); a version, unsigned
   8-bit, starting at 1; a name of lower-case ASCII letters, digits, `.`
   and `_`, at most 32 bytes, unique in the catalogue; a severity (5.1,
   point 2); an audience (admin, operational, audit or debug); a
   subsystem (5.1, point 3); at most 8 payload fields (separate from the
   audit envelope of 5.2, point 7); a message template; a meaning; a
   remedy; a non-empty set of producer roles; and whether it requires the
   daemon-only audit actor.
   - **Pre-publication O2 check and capacity:** no entry has shipped in a
     public release candidate or public release, so none is frozen under
     O2, point 2, or O38, point 4. The diagnostic stream has 8 closed
     subsystems (6 entries today); planned audit operations (O9, point 5;
     O10, points 4, 8 and 9; `docs/specs/state-directory.md` G22 and G24)
     total a few dozen entries. Splitting the 16-bit space in half leaves
     over 32,000 ids for each stream.
   - **Stream validation stays separate from provider identity:**
     `catalogue::find(stream, id)` checks both `stream` and `id`, and
     routing, rate limiting, redaction, direct-write refusal, journald
     `MESSAGE_ID` stream tags and syslog facility/`MSGID` selection all
     key on `Stream`, never on numeric id range.
   - **Direct Windows id mapping and `unique_provider_keys` (issue #94,
     part (a)):** Windows identifies a manifest-based event's fields by
     `(provider, id, version)` under the one ETW provider GUID (Context
     2; O8, point 3; O38, point 4). Because ids are globally disjoint in
     `catalogue::ALL`, the manifest generator in `cargo xtask events`
     maps each entry's `(id, version)` directly without any sink-only id
     offset or translation; how the six audit envelope fields enter a
     Windows event's template (and the macOS sink mapping) is owed in
     issue #94 (2, point 2; 10.6). Its `unique_provider_keys` check
     asserts that every generated `<event>` under the provider has a
     distinct `(value, version)` matching `catalogue::ALL`, and
     `--self-test` plants a duplicate `(id, version)` across streams and
     proves the generator refuses it. `[ADR 0004 Context 2, O1.2, O1.4,
     O2.6, O8.3, O38.4: Working, Firm]`
2. Severities are the eight of RFC 5424, section 6.2.1, with the same
   numbers: emergency 0 to debug 7 `[R1 §6.2.1: CONFIRMED]`. journald's
   `PRIORITY` uses the same numbers `[J2: CONFIRMED]`.
3. Subsystems are a closed list: `events`, `daemon`, `rx`, `server`,
   `volume`, `cache`, `config`, `adapter`. A closed list bounds the rate
   limiter's state (5.6). `[OWN]`
4. A field has a name (lower-case ASCII letters, digits and `_`, at most
   24 bytes, unique within its event), a kind (5.2), a data class (5.4),
   and whether it is required. A static text field also has its list of
   choices: 1 to 32 bytes of printable ASCII each; no other kind has
   choices. An unsigned field has a maximum, `u64::MAX` unless the
   catalogue sets a lower one; a larger value is refused
   (`ValueNotAllowed`). `events.over_size`'s `event` takes at most
   65,535, since an event id is 16 bits (O2, point 6), and `build`
   verifies that it lies within the named `stream`'s reserved range
   (`1..=32,767` for diagnostic, `32,768..=65,535` for audit;
   `ValueNotAllowed` otherwise). An event has at
   most one server text field. `[OWN]`: the name
   limit keeps the journald field name of 5.8, point 4, within 5.8, point
   3; the choices bound every static value; one server text field keeps
   the size of a cut message growing with its length (5.10, point 2).
5. The template is text with `{name}` placeholders. Every placeholder
   names a field of the event, and the template holds no other `{` or
   `}`. `[OWN]`
6. An event is in the audit stream if and only if its audience is audit.
   Every audit event's producer roles are exactly the daemon. `[ADR 0004
   O9.1, O9.2: Firm]`
7. The catalogue has a version, `CATALOGUE_VERSION`, unsigned 16-bit.
   `[ADR 0004 O2.6: Firm]`
8. The first entries:

   | Stream | Id | Name | Severity | Audience | Subsystem | Fields (kind, class, required) | Producers |
   |---|---|---|---|---|---|---|---|
   | diagnostic | 1 | `events.lost` | warning | operational | events | `reason` (static, public, yes), `count` (unsigned, public, yes) | all |
   | diagnostic | 2 | `events.suppressed` | notice | operational | events | `subsystem` (static, public, yes), `count` (unsigned, public, yes) | all |
   | diagnostic | 3 | `events.over_size` | warning | operational | events | `stream` (static, public, yes), `event` (unsigned at most 65,535, public, yes), `sequence` (unsigned, public, yes; set only with `stream` `audit`, and then only by the daemon, point 10) | all |
   | diagnostic | 100 | `server.unreachable` | error | admin | server | `server` (reference, reference, yes) | daemon |
   | diagnostic | 101 | `server.reachable` | notice | admin | server | `server` (reference, reference, yes) | daemon |
   | diagnostic | 200 | `volume.offline` | warning | operational | volume | `volume` (unsigned, identifier, yes), `message` (server text, server text, no) | daemon |
   | audit | 32,768 | `audit.gap` | warning | audit | daemon | `first` (unsigned, public, yes; unset with `kind` `possible-loss`, point 10), `last` (the same), `kind` (static, public, yes); daemon-only audit envelope (5.2, point 7) | daemon |

   Distinct Windows provider keys `(id, version)` on paper for `ALL`:
   `(1, 1)` `events.lost`, `(2, 1)` `events.suppressed`, `(3, 1)`
   `events.over_size`, `(100, 1)` `server.unreachable`, `(101, 1)`
   `server.reachable`, `(200, 1)` `volume.offline`, and `(32768, 1)`
   `audit.gap`.

   The static fields' choices: `events.lost` `reason`, the five loss
   reasons of 5.6, point 6; `events.suppressed` `subsystem`, the names of
   5.1, point 3; `events.over_size` `stream`, `diagnostic` and `audit`;
   `audit.gap` `kind`, the three kinds below.

   `events.over_size` is the "event dropped: over the size limit" event
   of ADR 0005, point 1.7. Its `stream` and `event` fields name the
   dropped event, and for an audit event `sequence` names the audit
   sequence it was assigned, so two lost occurrences of one audit id are
   told apart. Its template is `event dropped: over the size limit
   ({stream} event {event}, sequence {sequence})`, and for a diagnostic
   event `event dropped: over the size limit ({stream} event {event})`
   (point 10). Only the daemon assigns audit sequences (O9, point 1), so
   only the daemon may name one: another role naming an audit event is
   refused (`RoleNotAllowed`), and cannot raise a false audit-loss
   notice. `audit.gap`'s `kind` is one of
   `known-loss`, `uncertain` and `possible-loss` (ADR 0004, O9, point 4).
   `known-loss` and `uncertain` carry the range `first` to `last`, with
   `first <= last`. `possible-loss` carries no range: it reports events
   never admitted before a crash, which were assigned no sequence and
   whose number is unknown (O10, point 9). An absent range is the
   smallest representation O9, point 4, and O10, point 9, allow: no
   sentinel value that a reader could take for a sequence, and no second
   event id. Its message then says the count is unknown, as O10, point 9,
   requires: `unsequenced audit events may be lost, count unknown:
   {kind}` (point 10). Every `audit.gap` carries the bounded typed audit
   envelope of 5.2, point 7, with the daemon-only actor
   (`AuditActor::Daemon` and `AuditPrincipal::Absent`); its envelope
   `sequence` is the gap event's own audit sequence number, distinct from
   the lost range `first` to `last` (for a ranged gap, `build` refuses a
   `sequence` inside `first..=last` with `SequenceInLostRange`). No entry
   is published yet, so none is frozen (O2, point 2). `[OWN]`

9. Only the catalogue builds an `EventDef` or a `FieldSpec`: their fields
   are private to this crate, and other crates read them through methods.
   So every definition the builder, the limiter and the encoders see is
   one the catalogue's tests check (points 1 to 6). `[ADR 0004 O1.3:
   Working]`, `[OWN]` for the mechanism.
10. A definition may carry one condition: a static field (the selector),
    one of its choices, and a list of unsigned fields. When the selector
    holds that choice, none of the listed fields is set; with any other
    choice every one is, and their values never decrease in the order
    listed. The listed fields are required, so fitting never drops one
    (5.10, point 3); `build` exempts them from the required check only
    when the condition leaves them unset. A condition also has a
    template, which is the message when it leaves its fields unset and
    names none of them, and the roles that may emit the event with its
    fields set; `build` refuses any other role (`RoleNotAllowed`).
    `EventDef::template` is the base template,
    `EventDef::unset_template` the condition's and
    `EventDef::set_by` its roles; `Event::template` is the one that
    event's message uses.
    `events.over_size` has the condition `stream`, `diagnostic`,
    (`sequence`), set only by the daemon; `audit.gap` has `kind`,
    `possible-loss`, (`first`, `last`), set only by the daemon.
    `[ADR 0004 O9.1, O9.4, O10.9: Firm, Working]`,
    `[ADR 0005 1.7: Working]`, `[OWN]` for the mechanism.

### 5.2 Field values and secret types

1. A field's kind is one of: unsigned (from `u8`, `u16`, `u32`, `u64`),
   signed (from `i32`, `i64`), boolean, static text (`&'static str`, one
   of the field's choices, 5.1, point 4), server text (`ServerText`, 5.3),
   and reference (`Reference`, 32 bytes). `[OWN]`
2. A value is built only through the trait `FieldSource`, which is
   sealed: it is implemented for exactly the types of point 1, and no
   other crate can implement it. So no type outside that list can become
   a field: a token, a key, a session key or a Kerberos ticket is
   refused by the compiler. `[ADR 0004 O5.1: Firm]`
3. A static text value must equal one of its field's catalogue choices,
   and the event keeps the catalogue's own string, not the caller's. So
   no run-time text, however it was made, reaches an event as static
   text. Text that arrives at run time from outside the process reaches
   an event only as server text, which keeps none of it (5.3).
   `[ADR 0004 O5.3: Firm]`
4. A value's kind must equal its field's kind; a static value outside
   its choices, a value for a field the event does not have, a second
   value for one field, and a missing required field are each refused
   (7). `[OWN]`
5. `REDACTION_MARKER` is the text `[redacted]`. A secret type's `Debug`
   and `Display` print only the marker, written through
   `write_redacted`. This crate cannot force that on a type it does not
   own: each secret type's owner does it, and its tests check it.
   `[ADR 0004 O5.1: Firm]`
6. The limit: the type system refuses secret *types*; it cannot know
   where a value's bytes came from. Code that copies a secret's bytes
   into an integer or into a `Reference` defeats it, and a pure crate
   with no dependencies has no way to check the origin of bytes it is
   given. Secret types offer no accessor that does that, and review
   checks it. Bytes given to `ServerText` are counted and dropped, so
   only their number can reach a log (5.3); a `Reference` is the daemon's
   keyed hash (O6, point 2), and the daemon is the only producer of the
   events that carry one. `[OWN]`
7. **The bounded typed audit envelope (outside the 8 payload fields):**
   every audit event carries an `AuditEnvelope` holding ADR 0004, O9,
   point 3's six fields:
   - `CorrelationId`: 16 bytes, rendered as 32 lower-case hex digits;
   - `AuditHost`: 1 to `HOSTNAME_MAX` (64) bytes of RFC 5424
     `PRINTUSASCII` (`0x21` to `0x7E`), never `-` (`ReservedHost`, so
     RFC 5424's `HOSTNAME` is never the nil value, 5.9, point 3). When
     the machine's host name cannot satisfy those rules (empty, `-`,
     over 64 bytes, or holding a non-`PRINTUSASCII` byte), the daemon
     uses `AuditHost::from_os`, which returns the host name unchanged
     when valid or the fixed, bounded, visibly derived stand-in
     `[unusable-host:len=<N>]` (at most 40 bytes of `PRINTUSASCII`,
     never `-`), so audit records — `audit.gap` included — can always be
     built (O9, point 4);
   - `AuditActor`: `Daemon` (rendered as `daemon`, distinct from
     `Uid(0)`), `Uid(u32)` (`uid:<decimal>`), or `Sid(AuditSid)`
     (revision-1 decimal `S-1-<u32-authority>(-<u32-subauthority>){1..=15}`,
     accepting decimal authorities below 2^32 only, at most
     `AUDIT_SID_MAX` = 179 ASCII bytes: `S-1-` 4 bytes + 10-digit
     authority + 15 times 11-byte sub-authority; authorities of 2^32 or
     more use a hexadecimal form in Windows and are refused until a
     source for that syntax is registered);
   - `AuditPrincipal`: `Absent` (explicit absence, rendered as `-`, per
     `docs/specs/state-directory.md` G24), `Named(AuditPrincipalName)`
     (1 to `AUDIT_PRINCIPAL_MAX` = 384 bytes of `PRINTUSASCII`, never
     `-` and never starting with `[unusable-principal:len=`
     (`ReservedPrincipal`, so a named principal cannot imitate `Absent`
     or the unusable-principal stand-in), escaped up to 768 bytes), or
     `Unusable { len }` (rendered as `[unusable-principal:len=<N>]`, at
     most 45 bytes of `PRINTUSASCII`, never `-`). The 384-byte bound
     holds a local name or `name/instance` of up to 130 bytes, `@`, and
     the 253-byte maximum canonical `CellName`
     (`docs/specs/config-syntax.md` §5.7). When a caller-supplied
     principal cannot satisfy `AuditPrincipalName::new`'s rules (empty,
     `-`, starting with `[unusable-principal:len=`, over 384 bytes, or
     holding invalid UTF-8 or a non-`PRINTUSASCII` byte),
     `AuditPrincipal::from_untrusted` returns `Unusable { len }`, so the
     event is recorded with the marked form rather than dropped (O9,
     points 4 and 5); whether the operation is also refused is the
     operation's own rule. `audit.gap` uses `AuditPrincipal::Absent` and
     is unaffected;
   - `AuditOutcome`: closed static enum (`Success` -> `success`,
     `Failure` -> `failure`, `Uncertain` -> `uncertain`, `Recorded` ->
     `recorded`), never raw run-time text;
   - `sequence`: `u64`, this audit event's own sequence number. On a
     ranged `audit.gap`, `sequence` must lie outside `first..=last`
     (`SequenceInLostRange` otherwise), so no gap record reports its own
     sequence as lost.

   `AuditEnvelope::daemon_only` builds the explicit daemon-only envelope
   (`AuditActor::Daemon` and `AuditPrincipal::Absent`), required by
   `build` on every definition with `daemon_only_actor` (`audit.gap`).
   No constructor accepts a generic type or a secret type, so tokens,
   keys and tickets are refused by the compiler (O5, point 1).
   `AuditEnvelope`'s and `Event`'s `Debug` print no envelope values (O5,
   point 2). Weakening O9, point 3, to omit or make optional any of
   these six fields requires a superseding ADR. `[ADR 0004 O5.1, O5.2,
   O9.3: Firm]`, `[OWN]` for the concrete bounds and spellings.

### 5.3 Server-supplied text

1. `ServerText::from_wire` takes the bytes as they arrived and keeps none
   of them. It derives a fixed value at once: how many bytes arrived,
   counted up to `SERVER_TEXT_MAX` = 256, and whether more did (the value
   is then marked cut). `[ADR 0004 O5.2, O5.3, O6.1: Firm, Working]`; the
   bound is `[OWN]`, a bound on the encoded size.
2. Server text renders only as its derived value: `[server text, length
   N]`, `N` in decimal, followed by `TRUNCATION_MARKER`, `[truncated]`,
   when the value is cut. It holds only printable ASCII, never a `"` or a
   `\`, and none of the arrived bytes in any form, under every policy and
   in both encodings: escaping, truncating or quoting the arrived bytes
   would keep their readable content, and is not done. It is at most 25
   bytes, 36 with the marker. `[ADR 0004 O5.3, O5.4: Firm]`, `[OWN]` for
   the form.
3. Under a length limit (5.10, point 2) the derived value is written
   whole or not at all; when it is left out, the marker takes its place.
   `[OWN]`
4. `ServerText`'s `Debug` prints the derived value, as
   `ServerText("[server text, length N]")`. `[ADR 0004 O5.2: Firm]`
5. Static text, IronAFS's own, is written through one escape, so no
   field ever holds a control byte, a bare `"` or a bare `\`. Each byte:
   - `0x20` to `0x7E`, except `\` and `"`, is written as itself;
   - `\` is written as `\\`, and `"` as `\"`;
   - every other byte (controls, `0x7F`, and every byte of a non-ASCII
     character) is written as `\x` and two lower-case hex digits.

   The catalogue's choices are printable ASCII (5.1, point 4), so today
   only `\` and `"` would be changed. `[OWN]` for the escape alphabet.
6. The limit: an operator learns that the server sent text and how long
   it was, never what it said. Turning recognized server conditions into
   catalogue reasons is open (13, point 4).

### 5.4 Redaction

1. Data classes: **public** (counts, states, static text), **identifier**
   (paths, file names, native file ids, volume numbers), **server text**
   (written only as its derived value, 5.3), **reference** (an opaque
   reference, O6, point 2). No class holds a
   secret. `[ADR 0004 O5.1, O6.1: Firm, Working]`
2. Allowed pairs of kind and class: unsigned and signed with public or
   identifier; boolean and static text with public; server text with
   server text or identifier; reference with reference. The catalogue
   test refuses any other pair. `[OWN]`
3. The policy is `Policy::Routine` (the default) or
   `Policy::RevealIdentifiers`, which the configuration may set only
   under an administrator-locked policy whose changes are audited (O6,
   point 5; enforced by the configuration, not here).
   `[ADR 0004 O6.5: Working]`
4. Under `Routine`, a field of class identifier is omitted: no encoded
   field is written for it, and the message shows `[omitted]` in its
   place. Under `RevealIdentifiers` it is written. In the audit stream an
   identifier is written under either policy (O6, point 5: "catalogued
   audit fields"). `[ADR 0004 O6.1, O6.5: Working]`
5. Server text is written only as its derived value (5.3) under every
   policy: no policy and no fallback reveals any of its bytes. No policy
   reveals a secret, because no field can hold one (5.2).
   `[ADR 0004 O5.4: Firm]`
6. A field with no value (an optional one, or one a condition leaves
   unset, 5.1, point 10) is written nowhere, and the message shows `-` in
   its place where the template names it. A condition's own template
   names none of the fields it leaves unset. `[OWN]`
7. A direct write's fallback (5.5, point 2) omits every field of the
   class it cannot reach, under every policy and whether it is set: an
   identifier when the redaction policy is unreachable, a reference when
   the reference service is. No encoded field is written for it, and the
   message shows `[omitted]` in its place. A fallback only omits; it never
   writes what the policy would omit. `[ADR 0004 O4.4: Working]`

### 5.5 Building an event

1. `Event::builder(definition, role)` refuses a role the definition does
   not list (`RoleNotAllowed`). `[ADR 0004 O3.2, O9.2: Working, Firm]`
2. `EventBuilder::direct()` marks a direct write. It is refused for an
   audit definition (`DirectAudit`). `[ADR 0004 O4.5: Working]`
   `EventBuilder::direct_fallback(unreachable)` marks a direct write by a
   writer that cannot reach the daemon's redaction policy
   (`Unreachable::Policy`), its reference service
   (`Unreachable::References`), or both (`Unreachable::Both`). It is
   refused for an audit definition as `direct()` is. The fields of the
   class it cannot reach are omitted (5.4, point 7), and a required one
   may be left unset. A second declaration adds to the first and never
   clears it: `Policy` then `References`, in either order, omits both.
   `[ADR 0004 O4.4: Working]`
3. `EventBuilder::with(name, value)` sets one payload field (5.2, point
   4). `EventBuilder::with_audit(envelope)` attaches the audit envelope
   (5.2, point 7); it is refused on diagnostic events
   (`AuditOnDiagnostic`) and on a second call (`DuplicateField`).
   `EventBuilder::build()` refuses a missing required field
   (`MissingField`), except one a direct write's fallback omits or one
   the definition's condition leaves unset; a set field the condition
   leaves unset (`FieldNotAllowed`); condition fields whose values
   decrease (`ReversedRange`), as an `audit.gap` with `first` above
   `last`; condition fields set by a role the condition does not allow
   (`RoleNotAllowed`) (5.1, point 10); an audit event without an audit
   envelope (`MissingAuditEnvelope`); a daemon-only audit event with a
   user actor or named principal (`DaemonActorRequired`); a ranged
   `audit.gap` whose envelope `sequence` lies within `first..=last`
   (`SequenceInLostRange`); and an
   `events.over_size` `event` id outside its named stream's reserved
   range (`ValueNotAllowed`, 5.1, point 4). `with` refuses an unsigned
   value above its field's maximum (`ValueNotAllowed`, 5.1, point 4).
   An ordinary write, and a direct write with no
   fallback, keeps every required-field check.
   `[ADR 0004 O4.4, O9.3, O9.4: Working, Firm]`
4. An event holds at most 8 payload values, plus the optional audit
   envelope on audit events; the builder never allocates more.
   `[OWN]`
5. The `Debug` of an event or a builder shows the event's name, the
   direct flag, whether an audit envelope is present, and the names of
   the fields set, never a field or envelope value: redaction applies
   only when an encoder writes the event. `[ADR 0004 O5.2: Firm]`

### 5.6 Rate limiting and loss counters

1. `RateLimiter` keeps one bucket per subsystem, with a rate in events
   per second and a burst, both at least 1 and at most
   `LIMIT_MAX` = 1,000,000. The default is 10 per second with a burst of
   50. `[ADR 0004 O7.2: Working]`, `[OWN]` for the numbers.
2. `admit(definition, now)` takes `now` as nanoseconds on the boot clock,
   read by the caller through the `Clock` seam (`ironafs-time`); this
   crate has no dependencies (O1, point 1), so it takes the reading, not
   the seam's type. `[ADR 0004 O1.1: Working]`
3. The bucket is a virtual-scheduling rate check: with interval
   `T = 1e9 / rate` nanoseconds (rounded up, so the admitted rate never
   exceeds the configured one) and
   tolerance `tau = T * (burst - 1)`, an event at `now` is admitted when
   `now + tau >= tat`, and then `tat = max(tat, now) + T`. Each
   subsystem's `tat` starts at 0. A sum that
   would overflow 64 bits refuses the event (and counts it). `[OWN]`, a
   standard integer-only rate check.
4. An audit definition is always admitted and never touches a bucket:
   audit has its own capacity (O10, point 1). `[ADR 0004 O9.4: Firm]`
5. Every refusal increments that subsystem's suppressed count.
   `take_suppressed` returns and clears the counts as `events.suppressed`
   events, one per subsystem with a non-zero count. A refused event is
   never lost without a count. `[ADR 0004 O3.3, O7.1: Working]`
6. `LossCounters` counts, per reason, events not delivered: over the
   size limit, queue full, sink stalled, sink unavailable, and truncated
   (delivered but cut). Rate-limit refusals are counted by the limiter
   (point 5), not here. Callers record the reasons this crate cannot see
   (queue full and the sink reasons) and the encoders' results.
   `take_lost` returns and clears them as `events.lost` events.
   `[ADR 0004 O3.3, O7.3: Working]`
7. Counters saturate at `u64::MAX`: a count is a clamped value (coding
   standards rule 2), and a counter that stops at its maximum still says
   "at least this many". `[OWN]`

### 5.7 Metrics and health

1. `Counter` is a saturating 64-bit count. `Histogram<N>` has `N` fixed,
   strictly increasing upper bounds, `N` from 1 to 32, a count per
   bucket, an overflow count, a total count and a saturating sum.
   `[ADR 0004 O11.1: Working]`
2. `Health` is healthy, degraded or failed, with a set of reasons. Each
   reason has its level; the health's level is the worst of its reasons'
   levels, and healthy when it has none. The reasons in this part are:
   audit sink stalled (degraded, O10, point 6), audit admission
   unavailable (degraded, O10, point 10), log sink stalled (degraded),
   events lost (degraded), state unusable (failed). `[ADR 0004 O11.6,
   O10.6, O10.10: Working]`

### 5.8 journald native-protocol encoding

1. A message is a sequence of fields. A field whose value holds no
   newline is written as the name, `=`, the value and a newline. A field
   whose value holds a newline is written as the name, a newline, the
   value's length as a little-endian unsigned 64-bit integer, the value,
   and a newline `[J1: CONFIRMED]`. No value this encoder writes holds
   a newline (point 5); the second form is still implemented and tested.
2. Field names may not hold `=`, control or non-ASCII characters, or be
   empty `[J1: CONFIRMED]`. Names starting with `_` are trusted fields the
   journal sets itself, and are ignored if a client sends them
   `[J1: CONFIRMED]`, `[J2: CONFIRMED]`.
3. This encoder writes only names of upper-case ASCII letters, digits
   and `_`, starting with a letter, at most 64 bytes: a stricter rule
   than point 2, so a name is never refused or treated as trusted.
   `[OWN]`
4. Fields, in this order:
   - `MESSAGE`: the template with each placeholder replaced (5.4);
   - `MESSAGE_ID`: 32 lower-case hex digits `[J2: CONFIRMED]`: the
     constant prefix `771546f4bcf0d0b7054f7530`, then the stream (`0001`
     diagnostic, `0002` audit), then the id, each 4 hex digits. One
     identifier per stream and id, the same for every version, so the
     journal catalogue keys on the event's meaning (O2, point 1). `[OWN]`
   - `PRIORITY`: the severity's number as a decimal string
     `[J2: CONFIRMED]`;
   - `SYSLOG_IDENTIFIER`: the application name (5.9, point 3);
   - `IRONAFS_EVENT`, `IRONAFS_EVENT_VERSION`, `IRONAFS_EVENT_NAME`,
     `IRONAFS_STREAM`, `IRONAFS_SUBSYSTEM`, `IRONAFS_AUDIENCE`;
   - `IRONAFS_DIRECT=1` for a direct write; `IRONAFS_TRUNCATED=1` if any
     value was cut or any optional field dropped (5.10);
   - for an audit event, the six common audit envelope fields (5.2,
     point 7), in order: `IRONAFS_AUDIT_SEQUENCE` (decimal),
     `IRONAFS_AUDIT_CORRELATION` (32 lower-case hex digits),
     `IRONAFS_AUDIT_HOST` (escaped, 5.3, point 5), `IRONAFS_AUDIT_USER`
     (`daemon`, `uid:<u32>`, or decimal SID),
     `IRONAFS_AUDIT_PRINCIPAL` (`-`, escaped, or
     `[unusable-principal:len=<N>]`), and
     `IRONAFS_AUDIT_OUTCOME` (`success`, `failure`, `uncertain`, or
     `recorded`);
   - each written payload field, in catalogue order, as `IRONAFS_F_` and
     the field's name in upper case.
5. Values: unsigned and signed as decimal; boolean as `true` or `false`;
   static text escaped (5.3, point 5); server text as its derived value
   (5.3, point 2); a reference as 64 lower-case hex digits. `[OWN]`
6. The cap is `JOURNALD_MAX_DATAGRAM` = 16,384 bytes over the whole
   message (ADR 0005, point 1.7). An encoder may be given a lower cap,
   never a higher one, and a lower cap is qualified first (5.10, point
   6). `[ADR 0005 1.7: Working]`

### 5.9 RFC 5424 encoding

1. The message is `<PRI>1 TIMESTAMP HOSTNAME APP-NAME PROCID MSGID SD
   MSG`, fields separated by one space `[R1 §6: CONFIRMED]`.
2. `PRI` is the facility times 8 plus the severity `[R1 §6.2.1:
   CONFIRMED]`. The facility is 3 (system daemons) for the diagnostic
   stream and 13 (log audit) for the audit stream `[R1 §6.2.1:
   CONFIRMED]` for the numbers, `[OWN]` for the choice.
3. `TIMESTAMP` is the nil value `-` `[R1 §6: CONFIRMED]`: the local
   receiver stamps the time it receives. On a diagnostic event,
   `HOSTNAME` is the configured host name if it is 1 to 64 bytes of
   printable US-ASCII (`0x21` to `0x7E`), else `-`. On an audit event,
   `HOSTNAME` carries the audit envelope's `AuditHost` (1 to 64 bytes of
   `PRINTUSASCII`, never `-`), so the host is mapped directly into the
   header without duplicating it in `MSG`. `APP-NAME` is 1 to 48 bytes
   of printable US-ASCII `[R1 §6: CONFIRMED]`, checked when the origin
   is built. `PROCID` is the process id in decimal, or `-`. The 64-byte
   host name limit is `[OWN]` (RFC 5424 allows 255), so the size bound
   of point 7 holds.
4. `MSGID` is `ironafs.diag.<id>` or `ironafs.audit.<id>`, the id in
   decimal, at most 19 bytes (for `32,768` to `65,535`, all five digits,
   `ironafs.audit.32768` is 19 bytes), within RFC 5424's 32
   `[ADR 0004 O8.4: Working]`, `[OWN]` for the form.
5. `SD` is `-`: no structured data until a Private Enterprise Number is
   assigned `[ADR 0004 O8.4: Working]`.
6. `MSG` is printable ASCII only, so it is RFC 5424's `MSG-ANY` with no
   byte-order mark `[R1 §6.4: CONFIRMED]`. It is a list of `key=value`
   pairs separated by one space: `event=<name> v=<version>
   subsystem=<subsystem> audience=<audience>`, then ` direct=1` and
   ` truncated=1` where they apply, then for an audit event the five
   non-host envelope fields ` a_seq=<u64> a_corr=<32hex>
   a_user="<actor>" a_princ="<escaped>" a_outcome="<outcome>"` (host is
   in `HOSTNAME`, point 3), then for each written payload field
   ` f_<name>=<value>`, text values in double quotes, and last
   ` msg="<message>"` (5.8, point 4). Every text value is in quotes;
   static text and principal names are escaped (5.3, point 5), leaving
   no bare `"` or `\`, and server text is only its derived value (5.3,
   point 2), so no value can end early or imitate a pair: a reader that
   takes the pairs in order finds IronAFS's own keys first and the
   message last. `[OWN]`
7. The cap is `SYSLOG_FALLBACK_MAX` = 480 octets over the whole message:
   RFC 5424, section 6.1, requires every receiver to accept that much
   `[R1 §6.1: CONFIRMED]`, `[ADR 0005 1.7: Working]`. With the largest
   header this section allows, `events.over_size` and every complete
   one-range or unsequenced `audit.gap` (at id 32,768 with its full
   daemon-only audit envelope, at the largest values their fields can
   take) encode within 480 octets (477 octets worst case, 10.5), so the
   default cap always qualifies (5.10, point 6). Neither cap may be
   raised without receiver and transport qualification evidence (ADR
   0005, point 1.7; issue #94, part (d)).

### 5.10 Fitting to the cap and marking truncation

1. Each candidate message is first written into a counter that keeps no
   bytes, so its exact size is known before anything is allocated. The
   one output buffer is allocated at the chosen message's exact size,
   after it is known to fit. Every other allocation is bounded by the
   catalogue (at most 8 fields, static text from the choices) and by
   `SERVER_TEXT_MAX`. The first candidate is the whole message; if it
   fits the cap, it is the result.
2. Otherwise the encoder finds the largest length `L` such that, with
   each server text value written whole if its derived value is at most
   `L` bytes and as the marker alone if not (5.3, point 3), and
   `truncated` set, the message fits. It searches by bisection over `0..`
   the longest derived value (at most 25 bytes, 5.3, point 2). Below the
   whole length every candidate carries only the marker, so the search
   ends with the derived value left out; the size never falls as `L`
   grows, since an event has at most one server text field (5.1, point
   4).
3. If even `L = 0` does not fit, it drops every optional field, marks
   `truncated`, tries the server text whole, and then searches again as
   point 2 says. With point 1, that is at most 24 encodings of one event.
4. If that does not fit either, it returns `OverSizeLimit` with the
   event's stream and id, and nothing else. The identity and required
   fields are never cut beyond point 2, so an encoding that is returned
   always holds them. `[ADR 0005 1.7: Working]`
5. The result says whether it was truncated; the caller records it in
   `LossCounters` (5.6, point 6). For `OverSizeLimit`, the caller builds
   `events.over_size` with `Event::over_size(dropped, role, delivery)`,
   where `dropped` is `Dropped::Diagnostic { id }`, or `Dropped::Audit {
   id, sequence }` with the audit sequence the caller assigned (the error
   carries no sequence: the encoder never sees one; only the daemon may
   name one, 5.1, point 8), and `delivery` is how the refused event was
   being delivered, `Delivery::Ordinary` or `Delivery::Direct`, so a
   direct write's replacement carries the direct flag (O4, point 2). It
   sends that through the same encoder, with the same cap, and records
   the loss. `[ADR 0005 1.7: Working]`, `[ADR 0004 O4.2: Working]`
6. `with_cap` qualifies a cap before the encoder uses it: the encoder
   writes, whole, the largest records every sink must carry, at the
   largest values the builder accepts: `events.over_size` naming an
   audit event (`AUDIT_ID_MAX` = 65,535, sequence 2^64 - 1) and naming a
   diagnostic event (`DIAGNOSTIC_ID_MAX` = 32,767), each delivered both
   ordinarily and directly, and `audit.gap` (`id = 32,768`) of each kind
   (`known-loss`, `uncertain`, `possible-loss`) with its worst-case
   daemon-only audit envelope (64 bytes of `"` as host, which doubles to
   128 bytes escaped in journald, 16 `0xff` correlation bytes,
   `Uncertain` outcome, sequence 2^64 - 1) and `first` = `last` =
   2^64 - 2 where the kind has a range (same 20 decimal digits, keeping
   the gap's own sequence outside its lost range). If the largest exceeds the cap,
   `with_cap` refuses the cap with `CapError::Unusable { needed }` and
   the sink is not to be used. So a qualified encoder carries every
   replacement the builder can make and every complete daemon-only
   `audit.gap`: `events.over_size` can never substitute for a required
   `audit.gap`. Each encoder's own default cap qualifies (5.8, point 6;
   5.9, point 7); raising `SYSLOG_FALLBACK_MAX` or
   `JOURNALD_MAX_DATAGRAM` requires receiver and transport qualification
   evidence (ADR 0005, point 1.7; issue #94, part (d)). The largest
   mandatory record is now `audit.gap` (`known-loss`): the least
   qualified caps are 736 bytes for journald with the application name
   `ironafsd` (776 bytes with a 48-byte `SYSLOG_IDENTIFIER`), 431 octets
   for syslog with `ironafsd` and a 4-digit process id, and 477 octets
   with the largest syslog header (10.5). A qualified cap promises only
   these mandatory records. Every current catalogue entry fits at those
   qualified caps, so shortening server text, dropping optional fields,
   and `OverSizeLimit` refusal are exercised below qualification in each
   encoder's unit tests. Because the audit envelope is required and never
   shortened, a future non-daemon audit event with a long SID or
   principal (up to 1,417 octets on the largest syslog origin, or 802
   octets with a Unix uid and a 318-byte principal, 10.5, point 1) cannot
   be cut to fit and is refused with `OverSizeLimit` at the default
   syslog fallback cap (`SYSLOG_FALLBACK_MAX` = 480 octets) as well as at
   lower qualified caps; on a machine using only the syslog fallback,
   that event becomes a known loss reported by `events.over_size` and
   `audit.gap` (ADR 0005, point 1.7; 8, point 13; 10.6).
   `[ADR 0005 1.7: Working]`, `[OWN]` for the mechanism.

## 6. Arithmetic

1. Rate limiter: `now + tau`, `max(tat, now) + T` and `T * (burst - 1)`
   are checked; an overflow refuses the event and counts it (5.6, point
   3). `T` is at least 1.
2. Counters and the histogram's sum saturate (5.6, point 7).
3. Encoded lengths: every message is bounded by its inputs (at most 8
   fields, 256 kept bytes of server text, static strings), and the cap
   check compares the output length with the cap; no length from the
   outside is used to size anything.
4. The journald length prefix is the value's length as `u64`, from a
   `usize` by a checked conversion.

## 7. Errors and failure

1. `EventError`: `RoleNotAllowed` (from `Event::builder`, or from
   `build` for a condition's fields, 5.1, point 10), `DirectAudit`,
   `UnknownField`, `KindMismatch`, `DuplicateField`, `ValueNotAllowed`
   (a static value outside its choices, an unsigned value above its
   field's maximum, or an `events.over_size` `event` id outside its
   named stream's reserved range), `MissingField`, `FieldNotAllowed`,
   `ReversedRange`, `SequenceInLostRange`, `MissingAuditEnvelope`,
   `AuditOnDiagnostic`, `DaemonActorRequired`, each naming the event
   and, where it applies, the field. No error carries a field or
   envelope value.
2. `EncodeError::OverSizeLimit { stream, id }`.
3. `OriginError`: an application name that is empty, longer than 48
   bytes, or not printable US-ASCII.
4. `LimitError`: a rate or burst out of range. `HistogramError`:
   `BucketCount` (no bounds, or more than `HISTOGRAM_BUCKETS_MAX`, 32) or
   `NotIncreasing` (bounds not strictly increasing).
5. Nothing in this crate panics; every failure is one of these values.
6. `CapError::Unusable { needed }`: a cap too small for the records of
   5.10, point 6, with the bytes the largest of them takes.
7. `AuditFieldError`: `EmptyHost`, `ReservedHost`, `HostTooLong`,
   `HostNotPrintable`, `InvalidSid`, `EmptyPrincipal`,
   `ReservedPrincipal`, `PrincipalTooLong`, `PrincipalNotPrintable`. No
   variant carries the refused value.

## 8. Security

1. **A component wants a token in a log.** It cannot make the token a
   field (5.2, point 2). A secret type's own formatting prints the marker
   (5.2, point 5).
2. **A server sends text with a newline and `MESSAGE=` or `PRIORITY=`,**
   hoping to add a journal field, or a control sequence for a terminal.
   No byte of the text is written (5.3): only its derived value, which
   holds no newline and no control byte, so nothing leaves its own field.
3. **A server sends very long text** to push the event's identity out of
   the cap. Its derived value is at most 36 bytes whatever its length
   (5.3, point 2), and fitting cuts server text first (5.10).
4. **A component other than the daemon sends an audit event.** The role
   check refuses it, and a direct write is never audit (5.5).
5. **A flood of events** from one subsystem is cut by its bucket, and
   every refusal is counted (5.6).
6. **A trusted journald field:** no name this encoder writes starts with
   `_` (5.8, point 3).
7. **A server reply holds a native path, a file name or credential
   text**, which would reach routine logs if written. None of its bytes
   is kept (5.3, point 1), so none reaches an encoding or `Debug` in any
   form, under either policy.
8. **A sink is given a cap too small for the loss report**, so the
   replacement of a refused event, or an audit gap, is refused too and
   the loss is silent. The cap is qualified before use (5.10, point 6).
9. **A replacement that cannot tell two lost audit events apart**, or a
   gap with a false range: an audit replacement names its sequence (5.1,
   point 8), and a reversed or misplaced range is refused (5.1, point
   10).
10. **A component other than the daemon reports an audit sequence as
    lost**, so an operator treats a real audit record as missing: only
    the daemon may name an audit event in `events.over_size` (5.1, point
    8).
11. **A direct writer declares one unreachable service, then the
    other**, and the second declaration clears the first, so an
    identifier is written under a revealing policy it cannot reach:
    declarations add (5.5, point 2).
12. **A direct write's replacement loses the direct flag**, so the
    record of where it came from is wrong: the replacement takes the
    refused event's delivery (5.10, point 5).
13. **A user supplies a long principal name on a machine with only the
    syslog fallback**, pushing a non-daemon audit event's required
    envelope past `SYSLOG_FALLBACK_MAX` (480 octets; 10.5, point 1).
    The envelope is never shortened, so the encoder refuses the event
    with `OverSizeLimit` (5.10, point 6). The loss is not silent: the
    caller sends `events.over_size` and an `audit.gap` (`known-loss`)
    naming the event's id and sequence (ADR 0005, point 1.7; O9,
    point 4), while the refused event's user, principal and outcome do
    not reach the syslog fallback. On journald (`JOURNALD_MAX_DATAGRAM`
    = 16 KiB) the same worst-case event fits whole (1,716 bytes, 10.5,
    point 1). Whether the first non-daemon audit entry needs a larger
    qualified syslog cap or another mitigation is open (10.6).

## 9. How the invariants are kept

| Invariant | Kept by | Test that fails if broken |
|---|---|---|
| O1.2: every field has a data class | `FieldSpec::class` is not optional; 5.4, point 2 | `catalogue::tests::every_field_has_an_allowed_class` |
| O2.6, O8.3, O38.4: disjoint 16-bit stream ranges, globally unique `(id, version)` under one Windows provider, stream validation kept separate from numeric id | `Stream::id_range`, `Stream::contains_id`, `catalogue::find`; 5.1, point 1 | `catalogue::tests::ids_are_unique_across_the_catalogue`, `catalogue::tests::ids_stay_within_their_streams_reserved_range`, `catalogue::tests::find_refuses_wrong_stream_for_valid_id`, `event::tests::over_size_refuses_event_id_outside_its_streams_range`, plus `unique_provider_keys` in issue #94, part (a) |
| O9.3 (Firm), O5.1, G24: bounded typed audit envelope outside the 8 payload fields, daemon-only actor on `audit.gap`, gap sequence distinct from lost range, no secrets, mapped to both sinks | `AuditEnvelope` and its bounded field types, `EventDef::daemon_only_actor`, `EventBuilder::with_audit`; 5.2, point 7; 5.8, point 4; 5.9, points 3 and 6 | the `compile_fail` doc-test on `AuditEnvelope`; `field::tests::audit_*`, `catalogue::tests::daemon_only_actor_is_set_only_on_audit_events`, `event::tests::audit_event_requires_audit_envelope_and_diagnostic_refuses_it`, `event::tests::audit_gap_requires_daemon_only_actor`, `event::tests::audit_gap_sequence_is_distinct_from_lost_range`, `it::journald::an_audit_gap_carries_the_audit_stream_and_its_own_message_id`, `it::syslog::an_audit_event_uses_the_log_audit_facility`, `it::fit::complete_gap_fit` |
| O3.2, O9.2: role check, audit only from the daemon | 5.5, point 1; 5.1, point 6 | `event::tests::builder_refuses_a_role_the_definition_does_not_list`, `catalogue::tests::audit_events_come_only_from_the_daemon` |
| O3.3, O7.3: refused records counted, in the part this crate holds: every limiter refusal is counted, and `LossCounters` counts what callers record. Builder refusals are errors returned to the caller, not events lost; recording encoder outcomes and delivering the drained summaries are the callers' (O3, O7; issue #94, part (d)) | 5.6, points 3, 5 and 6 | `limit::tests::suppressed_events_are_counted`, `limit::tests::loss_counters_record_and_take`, `it::limit::admissions_follow_the_specified_rule_and_every_refusal_is_counted` and `it::limit::every_short_sequence_follows_the_specified_rule` (their oracle is 5.6, point 3, written again in the test; decisions and counts compared after every operation; the second an exhaustive sweep, 10.5, point 3) |
| O1.3: events only from the catalogue | 5.1, point 9; 5.2, point 3 | the `compile_fail` doc-test on `EventDef`; `event::tests::with_refuses_a_static_value_outside_the_fields_choices` |
| O5.2: no value in `Debug` | 5.5, point 5 | `event::tests::debug_shows_no_field_value` |
| O5.3 in syslog: server text cannot imitate IronAFS's pairs | 5.9, point 6 | `it::syslog::server_text_cannot_imitate_the_key_value_suffix`, `it::syslog::every_encoding_is_printable_ascii_within_its_cap` |
| O4.5: a direct write is never audit | 5.5, point 2 | `event::tests::direct_audit_is_refused`, `event::tests::direct_fallback_of_audit_is_refused` |
| O4.4: a direct writer that cannot reach the policy or the reference service omits the affected fields; ordinary writes keep every required-field check | 5.4, point 7; 5.5, points 2 and 3 | `event::tests::a_fallback_direct_write_may_leave_an_unreachable_field_unset`, `event::tests::ordinary_and_plain_direct_writes_still_require_every_required_field`, `event::tests::a_fallback_omits_only_the_class_it_cannot_reach`, `event::tests::a_second_fallback_declaration_adds_to_the_first`, `it::redaction::a_second_fallback_declaration_keeps_identifiers_out_of_both_encodings`, `it::redaction::a_fallback_direct_write_omits_the_unreachable_reference_from_both_encodings`, `it::redaction::a_fallback_without_the_policy_omits_identifiers_under_every_policy` |
| O9.4: a gap's range is in order where sequences were assigned, and absent for unsequenced possible loss | 5.1, points 8 and 10; 5.5, point 3 | `event::tests::audit_gap_refuses_a_reversed_range`, `event::tests::a_possible_loss_gap_refuses_a_range`, `event::tests::a_sequenced_gap_requires_both_ends`, `catalogue::tests::every_condition_names_a_choice_and_required_unsigned_fields`, `it::journald::a_possible_loss_gap_writes_no_range`, `it::syslog::a_possible_loss_gap_writes_no_range` |
| O5.1: no secret type as a field; marker | 5.2 | the two `compile_fail` doc-tests on `FieldSource`; `it::redaction::formatting_a_secret_prints_the_marker` |
| O5.2, O5.3, O6.1: no byte of server text reaches a payload, a message or `Debug`, in any form, under either policy, in either stream | 5.3 | `field::tests::server_text_renders_only_its_length`, `it::server_text::no_printable_run_of_server_text_reaches_any_output`, `it::server_text::the_outputs_depend_on_server_text_only_through_its_length`, `it::server_text::credential_and_path_text_reaches_no_output` and `it::server_text::a_newline_in_server_text_cannot_add_a_journal_field` (each shown failing on a planted pass-through that escapes the arrived bytes); `it::server_text::a_planted_pass_through_is_found`; `it::server_text::text_holding_ironafs_own_words_is_not_taken_for_a_leak` (a run that IronAFS's own output for text of the same length holds is not evidence) |
| O5.4, O6.1: no policy changes server text's derived value; identifiers omitted | 5.4 | `redaction::tests::*`, `it::redaction::routine_logs_omit_identifiers_from_both_encodings`, `it::redaction::both_policies_yield_the_same_derived_value` |
| O7.2: per-subsystem limit | 5.6 | `limit::tests::subsystems_have_separate_buckets`, `it::limit::a_flood_admits_the_burst_and_counts_the_rest` |
| ADR 0005 1.7: caps, marking, over-size | 5.10 | `it::fit::*`, `journald::tests::optional_fields_are_dropped_when_cutting_text_is_not_enough`, `syslog::tests::server_text_is_left_out_whole_to_fit_and_marked`, `syslog::tests::an_event_whose_required_fields_do_not_fit_is_refused_below_qualification`, `syslog::tests::largest_origin_volume_offline_shortens_below_qualification`, `it::syslog::the_largest_over_size_event_fits_the_fallback_cap`, `it::syslog::the_largest_one_range_gap_fits_the_fallback_cap`, the cap properties in `it::journald` and `it::syslog` |
| ADR 0005 1.7, O9.1: the replacement names each lost audit occurrence, and only the daemon names one | 5.1, points 8 and 10; 5.10, point 5 | `it::fit::each_audit_replacement_names_its_sequence`, `event::tests::only_the_daemon_names_a_lost_audit_sequence`, `event::tests::with_refuses_an_event_id_above_16_bits`, `event::tests::over_size_refuses_event_id_outside_its_streams_range`, `event::tests::over_size_of_an_audit_event_requires_its_sequence`, `event::tests::over_size_of_a_diagnostic_event_refuses_a_sequence` |
| ADR 0005 1.7: every replacement and every complete `audit.gap` fit each sink used; no substitution for a required gap; caps below the qualified minimum refused | 5.10, point 6; 10.5, point 1 | `it::fit::complete_gap_fit`, `it::fit::a_cap_is_qualified_against_the_largest_loss_records`, `it::fit::the_largest_accepted_loss_record_fits_the_least_qualified_cap`, `it::fit::a_direct_replacement_fits_the_least_qualified_cap`, `it::fit::a_qualified_cap_refuses_caps_below_the_complete_gap_size`, `syslog::tests::an_event_whose_required_fields_do_not_fit_is_refused_below_qualification`, and the no-refusal assertions of the cap properties in `it::journald` and `it::syslog` |
| O4.2: a direct write's replacement carries the direct flag | 5.10, point 5 | `event::tests::over_size_carries_the_delivery_of_the_refused_event`, `it::fit::a_direct_replacement_fits_the_least_qualified_cap` (`IRONAFS_DIRECT=1` and `direct=1`), `syslog::tests::an_event_whose_required_fields_do_not_fit_is_refused_below_qualification` |
| O10.9: a possible-loss gap says its count is unknown | 5.1, points 8 and 10 | `event::tests::the_message_template_follows_the_condition`, `catalogue::tests::a_condition_template_names_only_fields_it_leaves_set`, `it::journald::a_possible_loss_gap_writes_no_range`, `it::syslog::a_possible_loss_gap_writes_no_range` |

## 10. Tests

Unit tests are in `crates/ironafs-events/src/<module>/tests.rs`, and use
only `core` and `alloc`. Integration tests are in
`crates/ironafs-events/tests/it/`, and property tests use
`ironafs-test-support`.

### 10.1 Golden vectors

Written by hand from sections 5.8 and 5.9, in
`crates/ironafs-events/tests/it/journald.rs` and `tests/it/syslog.rs`:
the complete bytes of `volume.offline` with a server message holding a
newline and a non-ASCII byte, which the vectors show only as its derived
value, under each policy, in both encodings (one fixture,
`golden_volume_offline` in `tests/it/support.rs`, serves both); of
`server.reachable` as a direct write (journald); of `events.lost` as a
direct write with no process id and an over-long host name (syslog); of
`audit.gap` (`id = 32,768`, `MESSAGE_ID` `...00028000`, `MSGID`
`ironafs.audit.32768`) with its complete daemon-only audit envelope in
both encodings, including the full possible-loss vector (syslog).
`tests/it/fit.rs` holds the syslog vector of `events.over_size` naming
an audit event (`32,768`) and the `complete_gap_fit` vectors, and
`tests/it/redaction.rs` holds that of a fallback direct
`server.reachable`. One vector in `src/journald/tests.rs` exercises the
length-prefixed journald form.

### 10.2 Round-trip properties

There is no decoder in the product. The tests carry a small journald
reader (`tests/it/support.rs`) and check, over generated events: the
encoding parses as 5.8, point 1, describes; every name meets 5.8, point
3; every value is printable ASCII; the output is within the cap; a
truncated output is marked; which fields are written follows from the
fields the generator set, the data classes and the policy, not from
another encoding; a cap is refused only when it is below the qualifying
size; and a qualified cap never refuses any current catalogue event on
either sink (refusal below qualification and same-origin replacement are
tested in `syslog::tests`). The generator follows 5.1, points 4 and 10.

### 10.3 Reject corpus

The refusals of section 7, each by its variant.

### 10.4 Fuzz target

None: the crate decodes nothing, and the fuzz registry classifies it so
(`fuzz/decoders.tsv`, the row `crate ironafs-events none`).
`ServerText::from_wire` takes untrusted bytes and only counts them; the
property tests over arbitrary bytes cover it.

### 10.5 Acceptance cases

1. **`complete_gap_fit` (for M2a-75 and issue #94, part (d)):** every
   `audit.gap` kind (`known-loss`, `uncertain`, `possible-loss`) at the
   final 5-digit audit id (`32,768`), with the maximum escaped
   daemon-only audit envelope (`AuditHost` of 64 `"` bytes, which is
   valid RFC 5424 `PRINTUSASCII` and doubles to 128 bytes escaped in
   journald; 16 `0xff` correlation bytes; `AuditActor::Daemon`;
   `AuditPrincipal::Absent`; `AuditOutcome::Uncertain`; `sequence` =
   `u64::MAX`), `first` = `last` = `u64::MAX - 1` where ranged (20
   digits, outside the gap's own sequence), and full
   headers and framing, fits both `SYSLOG_FALLBACK_MAX` (480 octets) and
   `JOURNALD_MAX_DATAGRAM` (16,384 bytes) untruncated and without
   substitution. `events.over_size` cannot substitute for a required
   `audit.gap`. Any cap below the qualified minimum is refused with
   `CapError::Unusable { needed }`. Neither cap may be raised without
   receiver and transport qualification evidence (ADR 0005, point 1.7;
   issue #94, part (d)).

   - **RFC 5424 syslog byte sums against 480 octets** (largest origin:
     64-byte `HOSTNAME`, 48-byte `APP-NAME`, 10-digit `PROCID`,
     `MSGID` `ironafs.audit.32768`):
     - Header: `<108>1 - ` (9) + `HOSTNAME` (64) + ` ` (1) + `APP-NAME`
       (48) + ` ` (1) + `PROCID` (10) + ` ironafs.audit.32768` (20) +
       ` - ` (3) = **156** octets.
     - Identity pairs (`event=audit.gap v=1 subsystem=daemon
       audience=audit`): **51** octets.
     - Daemon-only audit envelope pairs (` a_seq=<20>` 27 +
       ` a_corr=<32>` 40 + ` a_user="daemon"` 16 + ` a_princ="-"` 12 +
       ` a_outcome="uncertain"` 22): **117** octets.
     - `known-loss`: + payload (`f_first` 29 + `f_last` 28 + `f_kind`
       20 = **77**) + `msg` (69 + 7 framing = **76**) = **477 octets**
       (<= 480; 3 octets headroom). With the usual origin (`ironafsd`,
       4-digit `PROCID`, 64-byte `AuditHost`): **431 octets** (<= 480).
     - `uncertain`: + payload (**76**) + `msg` (**75**) = **475 octets**
       (usual origin: **429 octets**).
     - `possible-loss`: + payload (**23**) + `msg` (**73**) = **420
       octets** (usual origin: **374 octets**).
     - `events.over_size` (direct write naming audit id 65,535, sequence
       2^64 - 1, largest origin): 150 header + 136 pairs + 92 `msg` =
       **378 octets** (usual origin: **275 octets**).
     - Counterfactual (why `audit.gap` requires the daemon-only actor):
       a non-daemon audit event carrying a 179-byte `AuditSid` (+173
       over `"daemon"`) and a 384-byte `"` `AuditPrincipalName` escaped
       to 768 bytes (+767 over `"-"`) adds **+940 octets** -> **1,417
       octets** on the largest syslog origin (and even a Unix uid with a
       318-byte unescaped `user@<253-byte-cell>` principal adds +325
       octets -> 802 octets, exceeding 480 octets), and duplicating a
       64-byte host inside `MSG` would add 74–138 octets (551–615 octets
       > 480).
   - **journald native-protocol byte sums against 16,384 bytes (16 KiB)**
     (48-byte `SYSLOG_IDENTIFIER`, 64 `"` host escaped to 128 bytes):
     - Fixed fields (`MESSAGE_ID` 44 + `PRIORITY` 11 +
       `SYSLOG_IDENTIFIER` 67 + `IRONAFS_EVENT=32768\n` 20 +
       `IRONAFS_EVENT_VERSION` 24 + `IRONAFS_EVENT_NAME` 29 +
       `IRONAFS_STREAM` 21 + `IRONAFS_SUBSYSTEM` 25 + `IRONAFS_AUDIENCE`
       23): **264** bytes (`224` with `ironafsd`).
     - Daemon-only audit envelope (`IRONAFS_AUDIT_SEQUENCE` 44 +
       `IRONAFS_AUDIT_CORRELATION` 59 + `IRONAFS_AUDIT_HOST` 148 +
       `IRONAFS_AUDIT_USER` 26 + `IRONAFS_AUDIT_PRINCIPAL` 26 +
       `IRONAFS_AUDIT_OUTCOME` 32): **335** bytes.
     - `known-loss`: `MESSAGE` (78) + 264 + 335 + payload (`FIRST` 37 +
       `LAST` 36 + `KIND` 26 = 99) = **776 bytes** (with `ironafsd`:
       **736 bytes**; << 16,384).
     - `uncertain`: 77 + 264 + 335 + 98 = **774 bytes** (`ironafsd`:
       **734 bytes**).
     - `possible-loss`: 75 + 264 + 335 + 29 = **703 bytes** (`ironafsd`:
       **663 bytes**).
     - Counterfactual with 179-byte SID + 384-byte escaped principal
       (+940 bytes): **1,716 bytes** (<< 16,384).
   - **Qualified minima:** 477 octets (largest syslog origin), 431
     octets (usual syslog origin), 776 bytes (48-byte journald
     identifier), 736 bytes (`ironafsd` journald identifier). `with_cap`
     refuses 476, 430, 775 and 735 respectively.
2. A flood of 10,000 events from one subsystem at one instant admits the
   burst, and the suppressed count equals the rest exactly.
3. The rate limiter against a model of 5.6, points 3 and 4, written in
   the test (testing.md 5.2.2, M1, M3 and M4): every decision and every
   subsystem's suppressed count is compared after every operation, over
   random sequences, and over every sequence of up to 5 steps of a finite
   abstraction (rates 1 and 2, bursts 1 to 3, two subsystems and audit,
   time steps of 0 and of plus or minus half a second): 398,580
   sequences, within the sweep's bound of 1,000,000. The sweep prints
   the count of each (bucket state, event kind, time step) combination
   and fails unless exactly the reachable ones occur: an audit event
   meets no bucket, and a diagnostic event meets each bucket state,
   after each kind of time step.

### 10.6 Gaps

- The generator, its `unique_provider_keys` check, and its `--self-test`
  (issue #94, part (a)).
- The Windows Event Log / ETW template mapping and the macOS unified
  logging mapping of the six audit envelope fields (issue #94, parts (a)
  and (d); O2, point 2 freezes the Windows mapping at first release).
- Read-back of `complete_gap_fit` through journald and a syslog receiver,
  and the stalled sink: the transport (issue #94, part (d)) and the
  audit checkpoint (M2a-75).
- Fitting has two steps (5.10, points 2 and 3), and refusal is a third
  (5.10, point 4). Because every current catalogue entry fits every
  sink's least qualified cap (477 octets for the largest syslog header,
  736 bytes for journald with `ironafsd`), shortening server text,
  dropping optional fields, and `OverSizeLimit` refusal are all
  exercised below qualification in the encoders' unit tests at a cap set
  directly.
- First non-daemon audit entry on the syslog fallback: a long SID or
  principal pushes a non-daemon audit event past `SYSLOG_FALLBACK_MAX`
  (480 octets; 10.5, point 1), turning it into a known loss reported by
  `events.over_size` and `audit.gap` without its user, principal or
  outcome (5.10, point 6; 8, point 13). Before the first non-daemon
  audit entry lands, decide whether to accept that fallback degradation
  under ADR 0005, point 1.7, qualify a larger syslog cap with receiver
  and transport evidence (issue #94, part (d)), or record a bounded
  stand-in when only the syslog fallback is available.

## 11. Revisit if

- O1: an OS sink cannot carry a catalogue field type, or generated output
  for one sink cannot be kept in step by the build.
- O3: the IPC path is shown to delay or lose events that a direct write
  would have kept.
- O4: testing shows the direct path blocks a request or drops events a
  bounded queue would keep.
- O6: support cases show the default cannot diagnose common failures
  without a policy change, or a privacy review finds the references
  re-identify users.
- O7: a real outage shows the summaries hide the first cause.
- O8: an OS changes its logging interface, or a supported release cannot
  retrieve an entry written this way.
- O11: a site shows a need the metrics file cannot meet.
- ADR 0005, point 1.7: a larger syslog limit is qualified on the selected
  receiver, or the journald datagram limit is measured below 16 KiB.
- This specification: journald refuses a name 5.8, point 3, allows, or a
  receiver alters `MSG-ANY` text this encoder writes.

## 12. Sources

| Id | Kind | Source, version or date, locator | Used in |
|---|---|---|---|
| J1 | DOCUMENTATION | systemd project, "Native Journal Protocol", register row E75, <https://systemd.io/JOURNAL_NATIVE_PROTOCOL/>, read 2026-11-21 (claim record `[DES-043]`) | 5.8 |
| J2 | DOCUMENTATION | systemd project, systemd.journal-fields(7), register row E76, <https://www.freedesktop.org/software/systemd/man/latest/systemd.journal-fields.html>, read 2026-11-21 (claim record `[ADR-037]`) | 5.1, 5.8 |
| R1 | SPECIFICATION | RFC 5424, "The Syslog Protocol", R. Gerhards, March 2009, register row E77, <https://www.rfc-editor.org/rfc/rfc5424.txt>, sections 6, 6.1, 6.2.1, 6.4 | 5.1, 5.9 |
| D1 | DECISION | ADR 0004, parts 1 and 3 (Context 2, C4, O1 to O11, O38 point 4); ADR 0005, point 1.7; `docs/specs/state-directory.md` G24; `docs/specs/config-syntax.md` §5.7 | throughout |
| O1 | OWN | Choices marked `[OWN]`, each with its reason | throughout |

J1, J2 and R1 are rows E75, E76 and E77 of the register of editions
(`docs/specs/README.md`).

### 12.1 Observed behaviour

None yet. Read-back through journald and a syslog receiver belongs to the
transport (2, point 2).

## 13. Open questions

1. Where the sink caps live: this crate defines `JOURNALD_MAX_DATAGRAM`
   and `SYSLOG_FALLBACK_MAX` for fitting; the transport in `ironafs-os`,
   which may not depend on this crate (check-deps), defines the same
   values for its own check, and a test that sees both proves them
   equal. That test lands with the transport. Issue #94, part (d).
2. Whether `/dev/log` accepts RFC 5424 input (ADR 0005, point 1.7:
   UNVERIFIED). Issue #94, part (d).
3. The canonical secret wrapper, its zeroing, and where the redaction
   marker's text lives for it belong to the crates that hold secrets
   (5.2, point 5), decided when the first of them lands. Issue #94.
4. A bounded classification of server conditions. Server text now
   reaches a log only as its length (5.3), which tells an operator that
   a server explained itself but not what it said. The larger mechanism
   is a closed table, in the catalogue, from server conditions IronAFS
   recognizes (an error code, a recognized message, a volume state) to
   catalogue reasons, each a static choice, so `volume.offline` and its
   neighbours can say why without carrying server bytes. Deciding it
   needs the conditions the read path observes from real servers (the
   volume location and file-service specification's error handling)
   and which of them an operator acts on. Until then the derived value
   of 5.3 stands. Issue #94.

## 14. Review

[docs/reviews/2026-11-21-m2a-33-events.md](../reviews/2026-11-21-m2a-33-events.md).
