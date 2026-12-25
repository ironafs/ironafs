<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# 0013: Opening files and directories without a login

Status: proposed (2026-12-24). Raised in issue #80, as question Q15 of the
[namespace specification](../specs/namespace.md), which
[ADR 0012](0012-authority-on-a-path-under-afs.md) left to an ADR of its
own. Class S. A draft: no review seat has read it, and the owner has not
decided. Nothing in ADR 0004 or in a specification changes until he does.

## Summary for the owner

1. **The problem.** Today nobody can open a file or a directory in a cell
   without a login. One rule ties every open file to the rights and the
   volume state seen at the open; another forbids keeping anything that came
   over an unauthenticated connection. The first milestone is exactly such
   reads, so the whole client waits.
2. **The choice.** An open file without a login keeps a few values for
   itself, only to compare them. Every read asks the servers again: where
   the volume is, whether this caller may still read, and for the bytes.
3. File data is never kept. A directory that is being listed keeps its own
   list of names until it is closed, so that a long listing is one
   consistent list.
4. Nothing kept is shown to another program's request, to another user, or
   to anyone who is logged in to that cell. Logging in ends such open files.
5. **What a user notices.** Public cells can be read without a login. `cat`,
   `ls`, editors, compilers and running a program from `/afs` work.
6. It is slower than with a login: each read costs three requests to the
   servers where a logged-in reader's cache costs none.
7. If the volume moves, is released or is restored while a file is open, the
   next read fails with "stale" and the program opens the file again.
8. **The risk that stays.** Without a login nothing is authenticated.
   Whoever sits on the network path can answer in the server's place, and no
   comparison shows it. That was so before this decision.
9. A restore that repeats every value the client can compare is not seen: a
   read after it returns the restored bytes.
10. **What is asked.** One working point of ADR 0004 (C20) is amended. No
    firm point changes. The words to approve are under "For the owner's
    decision".

## Context

The facts are read from the project's own text (INSPECTED). None is a
measurement. The specifications are read as the change that follows ADR 0012
has them (#80).

1. **Two rules exclude each other.** C13, point 1 (Firm) binds a handle to
   its context and generation, the node, the open mode, the binding, the
   rights at open and the volume's incarnation. C20, point 1 (Working) lets
   data from an unauthenticated call live "only in that request's buffers".
   The rights and the incarnation's evidence come from such calls. So a
   handle of a caller without a credential has nothing to be bound to.
2. **How it is refused now.** ADR 0012, "Not decided here", refuses such an
   open until this ADR is accepted. The namespace specification (5.6.4,
   point 3) proves the path, resolves the name, and then fails `open`,
   `open_directory` and `create` with `OpenWithoutCredential`. A lookup,
   attributes, `access` and a path's steps are served.
3. **A request without a login already asks for everything again.** C20,
   point 2. The location cache keeps nothing for it between requests
   ([vl-fs-read.md](../specs/vl-fs-read.md), 5.6, point 3). A read is
   ordered status first, then the grant, then the fetch (its 5.6, point 1),
   and a grant is minted for one request and used once (its 5.7, point 9).
4. **Where the evidence of a volume's incarnation comes from.** Only a VL
   entry carries the compared values: the version ids, the serving site, its
   release state and the volume's type. A file-service reply carries none of
   them ([volume-incarnation.md](../specs/volume-incarnation.md), 5.1.1 and
   5.4, point 3). No value in a reply that M2a decodes is known to tell a
   restore; a restore in place can repeat every one of them, and a full dump
   carries each file's vnode, uniquifier and data version (its 5.7).
5. **A directory object is fetched whole.** It has up to 1023 pages of 2048
   octets ([directory-format.md](../specs/directory-format.md), 5.1). A
   layer asks for a listing in replies of bounded size, so a listing of any
   length needs several requests
   ([vfs-contract.md](../specs/vfs-contract.md), 5.5, point 3).
6. **A handle's listing is a snapshot.** C22, point 7 (Firm): a directory
   snapshot belongs to the handle that opened it, a cookie is checked
   against it and not against the live directory, and resuming needs a
   current grant on the live directory.
7. **Logging in ends such a handle already.** C14, point 3 (Working): a
   handle opened without a token is revoked when its context installs a
   token for that cell.
8. **SHA-256 has two callers and no more.** C5, point 1 (Working), by a
   dated exception of the owner. A digest of a listing would be a third.
9. **On Linux every open uses direct I/O** (L5, point 2), and mapped pages
   follow C15. So every read and every page fault of a program reaches the
   daemon as a read through the handle.

### Who can forge what

| Who | What they can do on an unauthenticated connection | What a rule here can do about it |
|---|---|---|
| Someone on the network path | answer any call in the server's place: location, status, rights, data, a directory. They can make every value agree with what the client compares (N5, point 2; O23) | nothing. It is the null class's residual. A rule can only keep the forgery inside the request it answered |
| Someone off the path | nothing, unless they guess a call's identity (ADR 0006) | ADR 0006 |
| The cell's own servers | serve wrong data for their own files (O23, first row) | nothing; out of scope |
| A false DNS answer or cell configuration | send unauthenticated traffic to another server (O23) | as the first row |
| Another local user | ask the daemon for what the first user's handle holds | everything. This is the one adversary these rules fully stop |
| The same user, later logged in | be answered from what was fetched before the login | everything (C19; decision 6) |

So the comparisons below are not a defence against an attacker. They are a
defence against honest change: a volume that moved, was released, restored
or made anew while a file is open.

### What a program may expect

A program that opened a file holds one file. Each read returns bytes of that
file as it is when the read is made; a file that changes between two reads
shows the change, as a local file does. A listing shows each name that was
there throughout once, and no name twice. A right taken away stops the next
read. No program expects a descriptor to be a snapshot of a file. None
expects a login, and none can be told that what it reads is not
authenticated.

## Decision

Points 1 to 8 are **Firm**: each is a security invariant. They say what must
hold. How it is held is for the specifications, as the items named under
"Specification items". Point 9 is **Working**.

**One word.** A **handle without a login** is a handle on an object in a
cell, opened for a caller whose context in that cell has no credential,
where the cell's admission allows that (ADR 0012, decision 5, point 5). A
handle on the dynamic root is not one: ADR 0012, decision 2 has it.

1. **It is opened as every handle is, and bound as C13, point 1 says.** The
   path is proven, the cell admits the request, and the server's own status
   reply to this caller in this request grants the right to the object. An
   undecided right refuses the open (ADR 0012, decision 4). C13 stands as
   written.
2. **What it keeps.** For itself alone, until it is released or revoked, the
   handle keeps what it is bound to: its open mode, the rights its open
   established, the object's key and kind, and the evidence of the volume's
   incarnation that its own calls observed. A directory handle also keeps
   its own snapshot of the listing (point 5). Nothing else from an
   unauthenticated call outlives its request.
3. **Kept values are compared. They never authorise and never choose.**
   Every operation on the handle that needs the cell makes its own fresh
   calls, in the handle's context: it finds the volume again, and it gets
   the server's own answer to this caller for this operation.
   - An operation is allowed only if the open established its right and
     the operation's own reply grants it. A right gained since the open adds
     nothing. A right that the fresh reply denies or leaves undecided
     refuses the operation, and nothing of that reply is served.
   - A difference between what the handle keeps and what the operation's
     own replies show revokes the handle (C14, point 3; C25, point 5) before
     anything of those replies is served. Its operations then fail as
     stale.
   - No kept value sends a request to a server that the operation's own
     fresh location reply did not name.
4. **File data is never kept.** Every byte that a read returns was fetched
   by that read's own request, and all the bytes of one reply are of one
   version of the file.
5. **A listing is one snapshot, and its handle's alone.** The snapshot is
   fetched whole, from one version of the directory, by the handle's own
   request. Only that handle's operations read it, and it ends with the
   handle. Every page of a listing, the first and each later one, needs the
   handle's own fresh grant to list the directory, from that request's own
   status reply, and unchanged evidence as point 3 says. Without both, no
   page is returned. C22, points 6 and 7 stand as written.
6. **Nothing crosses.** What the handle keeps is read by no other request,
   handle, context or user. It enters no cache and is found by no lookup. It
   never answers a request made under a credential. The handle is revoked
   when its opener's context gets a credential for that cell. A descriptor
   that is passed on keeps the handle's authority and no more (C13, point
   4): what comes through it is what its opener would get, unauthenticated,
   also where the recipient has a login.
7. **Release makes no call,** and frees what the handle kept.
8. **What this does not give.** The comparisons show a change that honest
   replies show. They authenticate nothing. Someone on the path can make
   every compared value agree, and a restore or a volume made anew can
   repeat every compared value. No text of IronAFS claims more for them.
9. **Working: every operation asks again.** An operation on such a handle
   costs a location call, a status call and, where it serves data, a fetch.
   Revisit if: M2a's measurement of calls for each request (namespace
   specification, Q18) shows the cost matters to users, and a design is
   shown that keeps points 3 and 6.

### The amendment of C20

C20 is Working, and is amended in place. Its two points and its trigger then
read:

> 1. Data from an unauthenticated call lives only in that request's buffers:
>    no cache entry, no shared fetch, no reuse. The one exception is what
>    ADR 0013 lets a handle opened without a login keep for itself: the
>    values it is bound to, which are only compared, and a directory
>    handle's own snapshot of its listing, which is served through that
>    handle alone.
> 2. Anonymous reads therefore fetch every time. Every read of a file
>    fetches its bytes again, and every operation on such a handle finds the
>    volume and asks for the right again.
>
> Revisit if: measurements of anonymous reads of public cells show the
> refetch cost matters to users, and a design is shown that keeps C19 and
> ADR 0013, points 3 and 6.

### Not decided here

- **`create` without a login.** M2a is read-only (O50, point 1). A `create`
  for a caller without a credential stays refused until the M3
  specification of writes says what such a handle may store.
- **A layer that cannot tell opens apart** (C13, point 3; L9). ADR 0012,
  decision 1, point 7 binds its items. What holds a listing's snapshot
  there is that layer's specification. Until it is written, these rules are
  stated for a front end that names the open.
- **What a lookup costs without a login.** A lookup is no handle operation.
  It proves its path and reads its directory again at every request
  (namespace specification, 5.6.2, point 9, and Q18). This ADR does not
  change that, and gives a lookup nothing of a handle's snapshot.

### Points changed, with their status

| Point | Status | What happens to it |
|---|---|---|
| C20, points 1 and 2, and its "Revisit if" (ADR 0004, part 1) | Working | **amended in place,** to the text above |
| ADR 0012, "Not decided here", first paragraph | Firm | **not superseded.** It refuses these opens "until that is accepted"; the acceptance of this ADR is that event. ADR 0012 gets a note, and its consequence "Public cells cannot be read without a login until the ADR on such opens" a note that the ADR exists |
| C13, points 1, 2 and 4 | Firm | unchanged. Decisions 1 to 3 and 6 say how they are met |
| C14, point 3, last sentence | Working | unchanged. Decision 6 states the same for these handles as a firm rule, so that an amendment of C14 cannot remove it |
| C16, points 2 and 3 | Firm | unchanged. A reply to a handle's operation is fenced and checked at submission as any reply that is never cached |
| C18, points 1 and 3; C19, point 1 | Firm | unchanged. The snapshot is a private entry of the opener's context, held by its handle; decision 6 |
| C22, points 1 and 4 to 7 | Firm | unchanged. Each page has its own current grant, and the cookie is checked against the handle's own snapshot |
| C5, point 1 | Working | unchanged. No digest is used |
| C25, point 5; O22, points 3 and 5; N4; N5 | as marked there | unchanged |

Under the options not taken, more would change: (a) needs an exception to
C22, point 7 (Firm) and a third caller for C5, point 1; (b) supersedes C13,
point 1 (Firm).

### Specification items

Each is a named item of the page that owns it, written and reviewed in a
change of its own after the decision. None is decided here. Until a page has
its item, its refusal stays in force.

| Item | Page | What it must say |
|---|---|---|
| H1, the kept evidence | volume-incarnation.md, 5.4, point 1; namespace.md, 5.8, row I4 | which values a handle without a login keeps, which reply carries each, and what counts as a difference. It includes the file's kind, and a data version lower than one the handle has seen (C25, point 4). Where a volume has several sites: an operation uses the site the handle was opened on if its fresh entry still names it unchanged, and otherwise the handle is revoked |
| H2, the calls of one operation | vl-fs-read.md, 5.6, points 1 and 3; 5.7, point 9 | the order of the location call, the status call and the fetch, and what is compared after each. Whether the status call before a fetch may be left out where the fetch's own status record decides and nothing is cached: it would save one call for each read |
| H3, the listing | vfs-contract.md, 5.5, point 3 and 5.9, point 2; namespace.md, 5.8, rows A8 and V8 | when the snapshot is fetched, that every fetch of it shows one data version, its bound and the account it is charged to (C27, point 4), what a listing begun again at cookie 0 does, and what a page's submission compares |
| H4, the open | namespace.md, 5.6.4, point 3, its gate, its error `OpenWithoutCredential`, case N33 and Q15 | the order of an open without a login, and that `create` stays refused |
| H5, the fence | callbacks.md, 5.6, points 2 and 3 | the fence of a handle operation's replies, which are never cached, and of the snapshot |

### Tests

Each is a named acceptance case of the page in brackets, shown failing on a
planted fault first, and each has a positive control, so that a client that
refuses everything fails it.

1. **Open** (H4). A caller without a credential opens a file the server
   lets it read: a handle. With the right denied: `access`. With it
   undecided: refused. Planted fault: the open succeeds without the status
   reply's grant.
2. **Read** (H2). Two reads through one handle each send their own calls;
   the second is served nothing from the first. Planted fault: the second
   read is answered from the first's bytes.
3. **A listing of one page** (H3). A directory whose listing fits one reply
   is listed, with its own grant. Planted fault: the page is returned
   without a status call.
4. **A listing that needs a second request** (H3). The directory gains and
   loses names between the two requests: the second page continues the
   first list, no name is lost or doubled, and its own status call was
   made. The right to list is then taken away: the next page is refused,
   though the snapshot is held. Planted faults: the page is returned with
   no fresh grant; a second handle of the same caller is given the first's
   cookie and is answered.
5. **Release** (H3). Release sends no call; afterwards the handle's cookie
   and its values answer nothing.
6. **A volume that changes between two reads** (H1). The location reply of
   the second read shows another site, another release state, or another
   id: the handle is revoked and no byte of the second reply is returned. A
   new open then reads. With every value equal, the read is served.
   Planted fault: the comparison is left out.
7. **A right gained** (H2). The open established reading only; the server
   later grants more: the handle allows what it allowed.
8. **A login** (H4). The opener gets a credential for the cell: the handle
   is revoked, and a new open is made under the credential and is served
   nothing of the old handle's.
9. **Another reader** (H3, H4). Another user, another handle of the same
   user, and a lookup in the same directory are each served nothing of what
   a handle keeps: each sends its own calls. Planted fault: a lookup is
   answered from an open handle's snapshot.
10. **A passed descriptor** (H4). A process with a login in the cell reads
    through a descriptor it was given: the calls go out unauthenticated, in
    the opener's context, and nothing enters the recipient's cache.

## Worked cases

In each, the caller has no credential in the cell and the cell allows that.
"Location call" is `vl.get_entry_by_id`, with `vl.get_addrs` where the entry
names its server by identity.

1. **Open.** `open` of `f` for reading. The path is proven as for any
   request. A location call finds the volume; a status call for `f` returns
   the caller's mask; the evaluator grants `read`. The handle is made and
   keeps: read mode, the right to read, the key and kind of `f`, and the
   location reply's compared values. Had the evaluator left `read`
   undecided, no handle would exist.
2. **Read.** `read` of 128 KiB at offset 0. A location call: its values
   equal the handle's. A status call: the mask still grants `read`. A
   fetch: its status record shows a regular file, and the bytes are
   returned. Nothing of the three replies is kept but the evidence that
   item H1 names.
3. **A listing of one page.** `open_directory` of `d`, as case 1 with the
   right to list. `read_directory` at cookie 0: a location call and a
   status call, which grants listing; the directory object is fetched whole
   and becomes the handle's snapshot; the entries that fit the budget are
   returned, and the listing ends.
4. **A listing that needs a second request.** As case 3, but the listing
   does not end. The next `read_directory` carries the cookie: a location
   call, whose values are equal; a status call, which still grants listing;
   then entries from the snapshot, from the cookie's place on. The
   directory is not fetched again, and its new data version does not fail
   the page (C22, point 7).
5. **Release.** `release` or `release_directory` sends no call. The kept
   values and the snapshot are freed, and a cookie of that handle is
   answered as stale by any other.
6. **A volume that changes between two reads.** The volume is moved after
   the first read. The second read's location call names another server.
   That differs from the handle's evidence: the handle is revoked, no fetch
   is sent for it, and the read fails as stale. The program opens `f`
   again, and that open and its reads go to the new server.

## The options

- **(a)** The handle keeps values that are only compared. A directory handle
  keeps the cookies' positions, the directory's version and a digest of the
  listing; every page fetches the directory again and compares. This is what
  the namespace specification's Q15 recommends.
- **(b)** The handle is bound to less: its context, node, mode and binding.
  Every operation is a fresh request, with nothing compared.
- **(c)** Such opens stay refused.
- **(d), chosen.** As (a) for a file. A directory handle keeps its own
  snapshot instead of a digest, and each page needs a fresh grant.

### Against C13, C16, C20 and C22

| Point | (a) | (b) | (c) | (d) |
|---|---|---|---|---|
| C13.1 Firm: what a handle is bound to | met: the bound values are kept | **superseded:** no rights at open, no incarnation | met: no handle | met, as (a) |
| C13.2 Firm: rights at open, cut by the current rights | met | not met: a right gained later counts | – | met |
| C13.4 Firm: a passed descriptor | met | met | – | met |
| C16.2 Firm: a fenced reply is never served | met | met | – | met |
| C16.3 Firm: the check at submission | met; the page of a listing is compared with a digest | met | – | met; the page is checked as C22.7 and the contract's 5.9 already say |
| C20.1 Working: nothing outlives its request | **amended:** compared values outlive it | unchanged in words, but the node's key is all the handle has | unchanged | **amended:** compared values and one handle's snapshot outlive it |
| C20.2 Working: fetch every time | met | met | – | met for file data; a listing's later pages are not fetched again |
| C22.1 Firm: a grant from the reader's own status reply | met, for one request each | met | – | met, for one request each |
| C22.4 Firm: a grant binds the incarnation | met | not met | – | met |
| C22.5 Firm: when a grant is checked | met | met | – | met |
| C22.6 Firm: a resumed listing needs a current grant | met by the page's own fetch | met | – | met by the page's own status call |
| C22.7 Firm: the cookie is checked against the handle's own snapshot | **exception needed:** there is no snapshot | **exception needed** | – | met as written |
| C5.1 Working: SHA-256 has two callers | **amended**, or another algorithm is decided | unchanged | unchanged | unchanged |

### What goes wrong, by event

| Event | (a) | (b) | (d) |
|---|---|---|---|
| The volume moves between two reads | seen in the location reply: the handle is revoked; the program opens again | not looked for: the read goes to the new site | as (a) |
| The volume is released, or restored to another site | as a move | not looked for | as (a) |
| A restore in place, or a volume made anew, that repeats every compared value | not seen. A read returns the restored bytes, which after a volume made anew can be another file's under the same number. A lower data version is seen (H1) | not seen | as (a) for a file |
| The same, between two pages of a listing | the digest differs: stale | a listing mixed from two directories, if the version repeats | the listing goes on from its snapshot: one list, of the directory as it was |
| The directory changes between two pages | stale; the program lists again | stale, by version | the listing goes on, as with a login |
| The file is replaced under its name | the handle keeps the old object; the server answers for it or refuses | as (a) | as (a) |
| The right is taken away | the next operation's own reply denies it | as (a) | as (a); the next page is refused |
| A right is added | adds nothing | **adds to the handle** | adds nothing |
| Someone on the path answers | they decide what that request returns. Nothing they sent outlives it but compared values, which can only make later operations fail | as (a) | as (a) for a file. A forged directory stays that handle's listing until it is released |
| The opener logs in | revoked | revoked (C14.3) | revoked |

Option (c) has none of these and no anonymous read.

### What each costs in calls

Counted from the open on, as the specifications stand: an operation's
location call, then the status call, then the fetch
(vl-fs-read.md, 5.6, point 1). The walk to the object is the same under
every option and is left out. Where a server is named by identity, each
location call is two. The request counts are assumptions about the layer
(PROPOSED), to be measured in M2a: `cat` sends nine reads of 128 KiB, eight
with data and one that finds the end; a listing of 1000 names takes nine
`read_directory` requests.

| | (a) | (b) | (c) | (d) |
|---|---|---|---|---|
| open | 2 | 2 | refused | 2 |
| one read | 3 | 3 | – | 3 |
| **`cat` of 1 MiB** | **29**, 1 MiB fetched | 29 | 0, no file | **29**, 1 MiB fetched |
| one page of a listing | 3, the whole directory fetched each time | 3, as (a) | – | 3 for the first, 2 for each later one |
| **`ls -l` of 1000 entries, the listing** | **29**, the directory fetched nine times | 29 | 0 | **21**, the directory fetched once |
| the same, a directory at the format's limit (2 MiB, about 520 pages) | about 1560 calls and 1 GiB fetched | as (a) | – | about 1040 calls and 2 MiB fetched |
| `ls -l`, its 1000 lookups with attributes | at least 4000 calls and 1000 fetches of the directory, plus each walk | the same | every lookup is served; no open | the same |

- A directory of 1000 names is at least 16 pages, 32 KiB.
- With item H2's saving, a read is two calls and `cat` is 20.
- A logged-in reader with a cold cache needs about three calls for the same
  file, and none for a second `cat`.
- The last row is not this ADR's. It is the cost of C20, point 2 for
  lookups, which Q18 of the namespace specification measures. It is far
  larger than anything decided here, and the owner should know it before he
  reads the other rows as the cost of `ls -l`.

### Does a listing of more than one request need a digest?

No, under (d): the pages come from one snapshot, so there is nothing to
compare a second fetch with.

Under (a) it does. The directory's data version shows every change inside
one incarnation. It does not show a restore or a volume made anew that
repeats the version (C25, point 1), and then two pages would be of two
directories and be shown as one listing, which O22, point 3 forbids. Only a
digest over the listing closes that. It need not resist an attacker, since
whoever can forge the second fetch could forge the first; but it would be a
third use of a hash under C5, point 1, and it makes a listing cost a fetch
of the whole directory for each page.

## Consequences

- A caller without a login can open, read and list in a cell that allows
  it, once the specification items are in. One more thing still refuses
  every open on a real cell: the rights table of vl-fs-read.md, Q7, is
  empty, and ADR 0012, decision 4 refuses an open whose right is undecided.
- `cat`, an editor, a compiler reading headers and a program run from
  `/afs` work. Each read, and each page fault of a mapped binary, is three
  calls. Nothing is faster the second time.
- A file that is open while its volume moves, is released, or changes its
  site fails its next read as stale and must be opened again. A handle with
  a login behaves the same way (C25, point 5).
- A listing in progress is not disturbed by changes to its directory.
- An open directory without a login holds up to the directory's size, at
  most 2 MiB, in the daemon's memory, charged to its opener's account.
  Over the budget, the listing is refused as busy.
- **Residual: nothing here is authenticated.** A forged reply decides what
  one request returns. A forged directory, taken as a snapshot, stays that
  one handle's listing until it is released. It names no file to anyone
  else, and every name taken from it is looked up again by its own request.
- **Residual: a restore that repeats every compared value.** A read after
  it returns the restored bytes through the old handle. If a volume was
  made anew with the same id at the same site, they can be another file's.
- **Residual: a passed descriptor.** A logged-in program that reads through
  one reads unauthenticated data, and is not told. ADR 0012 states the same
  for a path into a cell without a login.
- The administrator's guide states the three, as O23, rule 3 asks.
- After the decision: C20 is amended, the notes are made, the index is
  updated, the sweep is run and listed under "Review", and the five
  specification items follow in changes of their own.

## Alternatives considered

- **(a), compared values and a digest for a listing.** It serves nothing
  that a handle kept, which is its merit. For a listing that buys nothing:
  a page that passes its digest is, byte for byte, the page the snapshot
  would have given. It costs a fetch of the whole directory for each page,
  an exception to a firm point (C22, point 7), a decision on the algorithm,
  and a failed listing whenever the directory changes. If the owner prefers
  it, the words are under "For the owner's decision".
- **(b), bind the handle to less.** It costs the same calls, since a
  request without a login must find the volume again anyway. It supersedes
  a firm point, lets a right gained later add to a handle, and reads a
  moved, released or restored volume with no comparison.
- **(c), keep refusing.** No amendment, and no anonymous read: M2a has no
  goal left.
- **(a) with the version alone, no digest.** It still has no snapshot, so
  it still needs the exception to C22, point 7, and it shows a mixed
  listing as one after a restore that repeats the version.
- **Let the handle keep the location it was opened on.** It would save a
  call for each read. A kept value would then choose where requests go, so
  one forged location reply at the open would steer every later read of
  that handle, also after the forger has left the path. Decision 3 forbids
  it.
- **A listing must fit one request.** No layer's reply holds a large
  directory.
- **Keep a file's bytes in its handle too.** A handle on a binary would
  hold the file for as long as the program runs: a cache under another
  name, which C20 exists to refuse.
- **Put the comparisons' mechanism in this ADR.** ADR 0012's first design
  did that and did not converge in review.

## For the owner's decision

Recommended, in these words:

> ADR 0013: approved as written. A handle opened without a login keeps only
> what it compares, and a directory handle its own listing; C20 is amended
> to the text the ADR gives.

If the owner wants no listing kept, option (a):

> ADR 0013: option (a). Nothing a handle keeps is served; a listing
> continues only if the directory read again has the recorded version and
> digest. C22, point 7 gets that exception, and the digest's algorithm is
> decided under C5, point 1.

That answer changes decision 5, the amendment of C20, the table of points
and item H3, and needs a new review of them.

If neither:

> ADR 0013: not accepted; opens without a login stay refused.

## Review

No round yet. Before the owner decides, this ADR needs its class's seats
from families that did not write it ([docs/workflow.md](../workflow.md),
section 2); it was written by a Claude model. The comparison table and the
list of changed points are what acceptance asks a second family to check.

The supersession sweep is run when the status changes, and listed here:
a search of `docs/` for C20, for "OpenWithoutCredential", for Q15 and for
"until the ADR on such opens", with every file that states the old rule read
in full.
