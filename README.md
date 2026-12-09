# xmip-core-report-capacity

The Capacity Report: what the node running here keeps in Xmip Storage and
how fast it grows, the room left beside it, and what waits in each queue.
A Report of [xmip-core-report](https://github.com/xmip-io/xmip-core-report),
a module of its own as every Report is (ADR-0072, amendment 2026-12-09),
one of Xmip's own, which xmip-core-operate carries into the runtime's list
(`operate::reports`).

## What it reads

A Report of data that already exists, which the runtime reads itself from
the node running on this computer, as the Throughput and latency Report
([xmip-core-report-throughput](https://github.com/xmip-io/xmip-core-report-throughput))
does, through the one reading of a publication into rows,
`report::published` (ADR-0072, amendment 2026-12-09; `src/lib.rs`). A row
for its Storage, where the node keeps Xmip Storage's files: the bytes they
take (`stored_bytes`), how fast they grew since the node started, in bytes
an hour (`growth_bytes_per_hour`), and the room left where it keeps them
(`room_bytes`), all at `<node>/storage`. Then a row per Send Port's queue,
what waits in it as Xmip Storage counts it — for a retry's due time, and
failed, for an operator's Retry or Dismiss, saying where one blocks its
sequence — and a row per Work Process whose queue holds Messages that
failed. Its states are the moods the node says: *done*, *exhausted*,
*stressed*, *holding*, *working*, *paused*, *fine*, the tally in that
order.

## Opening it

`xmip report Capacity --configuration <path>`, `Get-XmipReport -Name
Capacity -Configuration <path>` and the Reports view open it.

## Tests

`src/tests.rs`, over the one installation a test composes
(`report::fixture::Composed`), publishing what a test says.
