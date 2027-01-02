<!-- SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com> -->
<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Reading one change
Two readers independently note the recording, change, cited rows and conclusion,
then compare. The program prints facts and makes no promise judgment.
A recording fault makes the whole recording unusable; unknown facts mean “not decided”.
Times are srv1 boot seconds from recording start. Match the exact object FID or
its volume FID (volume,0,0); for a volume change consider every object in that volume.
Use [window_begin_s, window_end_s]. Coverage must be yes: both ends allow srv1's
residual_spread_s, including window_end_s + spread <= min(end_s, capture_end_s).
A grant needs complete decoded request and answer, code 0, w0=1, w2=2 and positive
length_s. No packet of it may be unplaced. Its request began before the change;
use request_s, never reply_s, for age. A gap that could hide its earlier request
or a retransmission with uncertain first request prevents a decision.
Require boot_id=same and process_identity=same on both servers.
Between that grant's request and change begin, nothing could have ended it:
no 204 naming the object or its volume, no server 205/213, no client 147/65539,
and no Other call outside the harmless list 206,212,214,65538,65540.
Check calls that overlap this interval, not just their printed first time.
An unplaced packet or unexplained gap that could hide an ending also prevents a decision.
For “not told” these same conditions extend through the silence end. That is the
recording's end, or the begin_s plus residual_spread_s (srv1) of the FIRST later row
of Changes that has kind volume on this object's volume, or names the same object.
A later change of a sibling object does not end it. Object names map to FIDs by the
Grants table (q1.ro.readonly/rd1/rc1 lies in volume q1.ro.readonly).
At least 10 s must lie between window_end_s plus spread and that begin_s minus
spread; otherwise do not decide. An applicable 204 anywhere up to the silence end
prevents “not told”. Write down which end was used. Limit: a 204 more than those
seconds late, after the next change began, is taken for that change's own.
Let U be lifetime_quantization_s + both servers' residual_spread_s and
boot_offset_movement_s + all pre/post bracket widths; add full widths.
The printed jump is the intervention; residual spreads remove it.
Require request_s + length_s - window_end_s > U + 2 s, strictly.
For packet/change ordering allow srv1 residual_spread_s on either side;
if their possible times overlap, do not decide.
“Told”: that grant exists and a complete, decoded 204 naming the object or volume
has its FIRST request DATA strictly after change begin and inside the window.
No packet of that 204 may be unplaced. There must be no unexplained gap before
that first packet on its connection that could hide an earlier start of the same
call, even a gap before the grant. A retry's arrival is not its start.
“Not told”: that grant exists, the full window is covered, and no applicable 204,
unplaced packet or unexplained callback gap occurs from the grant through the silence
end.
Everything else is “not decided”. A gap is evidence, never a recording fault.
Use sender-specific serials and later_seen_serial@time to check reordered fills.
“New” starts at 1; “continued” was seen in an earlier recording and may have gaps.
“Unseen start” starts above 1 without prior sighting: its leading gap starts at 1,
with previous_s “-”. Serial 0 is unplaced; it cannot establish a stream's start.
The table prints a serial 0 packet's type and sender. Type 13 (version) with call 0 and
serial 0 from the client carries no call: it is no grant, no 204 and no ending, and prevents
nothing. Any other serial 0 packet stays an unplaced packet in the full sense.
Known client/srv1 control and Rx traffic is in Other traffic; ACK-only calls are
already in Connections. Neither creates uncertainty by itself.

Worked examples from synthetic captures.
healthy-base/: ctrl q1-d1 and q1-d2 are told; scope q1-child is told.
healthy-fwd/: q1-d1 is told: grant .020/.023, length 3600, window [30,35.05],
U=1.04; 3600.02-35.05=3564.97 > 3.04; first 204 at30.100, serial2 after1.
q1-d2 is not told: grant .030/.033, window [90,95.05], margin3504.98 >3.04;
covered to130, no applicable 204 or uncertain packet through end.
Each healthy recording includes control at both ends, srv1 calls, ACKs and 206/65538 answers.
Finding1 uses healthy-fwd: Other traffic and ACKs no longer block that not told.
finding-2/: leading serial1 missing before observed serial2; q1-d1 is not decided.
finding-3/: d2's 204 at50 ended its grant before90; q1-d2 is not decided.
finding-4/: invalid service grants and 204s are only unplaced; not decided.
finding-5/: other-volume grants remain; missing expected metadata is a recording fault.
finding-6/: spread .5 makes a late window uncovered; q1-d2 is not decided.
