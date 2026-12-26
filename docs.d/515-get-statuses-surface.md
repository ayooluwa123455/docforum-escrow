---
file: ARCHITECTURE_ESSENTIALS.md
after: "get_escrows(ids: Vec<u64>) -> Vec<Option<EscrowData>>"
---
get_statuses(ids: Vec<u64>) -> Vec<Option<EscrowStatus>> // IMPLEMENTED (Phase E5, issue #515) — read-only batch of get_status; None only for ids that were never created (settled escrows keep their Status entry, ADR 0013); results in input order, duplicate ids answered for each occurrence; at most MAX_GET_STATUSES = 128 ids (BatchTooLarge)
