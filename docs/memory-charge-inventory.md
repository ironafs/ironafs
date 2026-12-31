<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Memory charge inventory

The [process byte account](specs/process-byte-account.md) sets the
ownership rule. Each row names the issue that adds the charge. An
existing local cap still applies after the charge is wired in.

| Allocation or workspace | Who reserves and when | Issue that adds the charge |
|---|---|---|
| Process counter, reservation and failure bookkeeping | Composition creates the counter before work. Receipts are inline in the allocation owner. Fixed counters need no growing table. | #633, mechanism and test containers |
| Rx outgoing wire identities, live connections, handle/reverse map, retired pair set and inline call storage | Rx will convert the opaque maps and set to capped tables and charge their storage, including id reservations and retirement. Closing reuses the retired pair. | Idle service loop (not filed yet) |
| Outgoing Rx call request copy, reply prefix, out-of-order payloads, replacement buffers, ACK queue, outstanding send and encoded packet scratch | Rx will allocate its ACK and control workspace at start and charge ordinary copies before allocation. The in-process Completion follows the core workspace's disposal-before-settlement rule. | Idle service loop (not filed yet) |
| Incoming Rx first-contact/replay slots, per-peer rates, registered procedures, prepared answers, receive/send scratch, held datagrams, overload and drop reports | Rx will allocate the currently growing lab acceptor slot table at its cap before enabling admission. It keeps transport workspace and held overload bytes separate from ordinary call storage. The owner reserves any handoff queue and source reports before publishing them. | Idle service loop (not filed yet); broader callback transport and counters (not filed yet) |
| Datagram driver and service loop | The caller (Rx or composition) will charge net's userspace buffer bound. Composition will charge executor, terminal, timer, wake and handoff storage. The kernel's socket queues are outside the account. | Idle service loop (not filed yet) |
| Core link and permit records, saved endpoint and location/target records, active request copy and pending retirement | Core will convert its link map to a capped table, and charge its own request copy apart from Rx's. An identity and its close state live through retirement. | Idle service loop (not filed yet) |
| Core RPC and decoder scratch | Core will charge the codec's published bounds before invoking it for owned data: location/address lists, bulk results, directory slots/index/names, mount text, link target and fetch scratch. Borrowed views have no duplicate charge. | Idle service loop (not filed yet) |
| Core crossing records, edge index and inline user counters | Core mount tables reserve before adding an edge or assigning a node/handle/prefix user. Capacity includes both tables and both allocations during growth. A user stored in an existing record adds no independent allocation. | Idle service loop (not filed yet) |
| Core replay and operation proof | At request admission the core allocates the replay, ticket and proof buffers to their caps within `PROOF_BYTES`. Release on refusal, cancellation or settlement. | Idle service loop (not filed yet) |
| Node ids, reverse index, pending lookup and reference/alias state | Core reserves before publishing a node or growing either index. Charge both copies during growth and keep the charge through retained capacity. Forget releases state without growing a table. | Idle service loop (not filed yet) for lab tables; #91 for the wider node table and context pins |
| Core opens and directory marks | Core reserves capability table, handle record, location evidence, listing mark and any pending update before accepting open. Current listing snapshot is inline in a handle. Release and teardown use that record. | Idle service loop (not filed yet) |
| Per-request listing/read storage | Core reserves decoded directory and listing vectors, name backing buffers, file ids, optional kind batch/result scratch and the assembled read before building each. It will preallocate the kind-failure queue at its cap at startup. | Idle service loop (not filed yet) |
| FUSE ingress and publication | Driver will pay for its receive and terminal workspaces at startup and charge handles, owned input names, frames, dirent plans and notifications separately. It disposes of Completion and its buffers before settling or ending the core. The core's request workspace holds the charge until settlement or teardown. | Idle service loop (not filed yet) |
| FUSE session and open-request tables | FUSE driver converts `Session::pending` from a `BTreeSet` to a 4,096-ID table allocated at startup. The 32,768 B figure is for the converted table. The VFS open-request allowance is 1,024 per binding. | Idle service loop and threaded binding (not filed) |
| Configuration, endpoint lists and policy application | Composition will charge configuration's published source, parsed-value, diagnostic and staging bounds before invoking it, including both policies during replacement. | Startup wiring and accounted reload (not filed yet); #93 supplies the configuration schema and policy logic |
| Kept status, directory answers, data ranges, link text, name/negative lookup and location answers | Cache/core reserve values and indexes, including old/new generations and transient copy-on-admission. Bound entries, metadata and pins in bytes. Keep result validity and authority checks independent of residency. Evict admitted unpinned data within the local rules. | First kept answers (not filed yet) |
| Anonymous lab route pairs | The direct owner reserves 1,024 B per occupied name slot after reserving fresh work and safety room. At most two slots. The request pays for qualification, refresh and staging. | [Lab route trial](specs/cache.md#55a-kept-volume-routes) |
| Grants, rights and validation evidence for kept answers | Core/cache pay for the saved records and reverse links before an answer becomes reusable. One shared allocation carries one receipt. Per-request tickets, copies and pending publications are distinct. | First kept answers (not filed yet) |
| Callback trust, server/address, object and volume fence records, and invalidation/acknowledgement state | Core/cache admit backing space with the server, the retained answer or, on the wider tuple path, the uncached call before sending. The control path records breaks/resets and service loss with the safety workspace before reply. A subscription or binding pre-reserves its mandatory capacity. | Idle service loop (not filed yet) for safety and transport; first kept answers (not filed yet) for retained state; separate IPC binding work (not filed yet) for generated mandatory capacity |
| Diagnostics and audit | Composition will charge the event producer's published encoding bound and diagnostic queue storage. The audit owner will preallocate its separate queue, loss state and gap frame. | Event queue and audit wiring (not filed yet); #94 supplies the event contract |
| Local IPC connection, request, discard/body/decode, handler and ordinary output storage | The IPC caller in composition. | Not filed |
| DNS queries and negative-cell entries | Discovery owner in composition. | Not filed; #60 supplies the DNS contract |
| Learned security pins and their index | Core pin-store owner. | Not filed |
| Audit checkpoint and admitted/delivered ranges | Audit owner. | Not filed |
| GSS handshake and staging buffers | Caller in composition. | Not filed |
| Other quotas introduced after the first kept answers | The admitting component charges token and context tables, shared-pool indexes, dirty buffers, store or lock work, journal staging, and any lease or expiry queue before admitting that class. Persistent clean, dirty and journal bytes keep their own storage caps. Separate local quotas precede multi-context admission. | Accounted admission for these resources (not filed yet) |

Test servers, harness traces and the lab supervisor are separate from
the serving process. A benchmark records their memory separately.
Callback service and first-kept-answer issues must cover every
applicable row before claiming the serving process's growing capacity
is all charged.
