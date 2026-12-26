bump: minor
---
Issue #515 (Phase E5): added bounded read-only `get_statuses(ids)` in `queries.rs`. It reads only each id's `Status` entry and returns `None` for ids that were never created, so settled escrows keep answering their terminal status after their full record is reclaimed (ADR 0013). Results follow input order, duplicate ids are answered once per occurrence, and more than `MAX_GET_STATUSES = 128` ids returns `BatchTooLarge` before any status read. No storage layout or existing entry-point change.
