# Slashing History Module

## Overview

The Slashing History module provides permanent, queryable storage of all slashing events executed against bonded identities.

It ensures transparency, auditability, and accurate tracking of penalties applied over time.

This module integrates with the core `slashing.rs` logic and records every slash as an immutable history entry.

---

## Features

- **Append-only history** — Records cannot be modified or deleted
- **Per-identity indexing** — Efficient lookup by bonded identity
- **Timestamped events** — Uses ledger timestamp
- **Reason tracking** — Stores symbolic slash justification
- **Cumulative tracking** — Records total slashed after each event
- **Queryable records** — Supports full and indexed history retrieval
- **Derived totals** — Calculates total slashed from history

---

## Data Model

### SlashRecord

Represents a single slashing event.

| Field | Type | Description |
|------|------|-------------|
| identity | Address | Slashed bonded identity |
| slash_amount | i128 | Amount slashed in event |
| reason | Symbol | Slash justification |
| timestamp | u64 | Ledger timestamp |
| total_slashed_after | i128 | Cumulative slashed total |

---

## Storage Design

Storage uses a contracttype enum for efficient keying:

## Evidence Linking (Issue #1926)

Slash records can be associated with evidence submitted via the Evidence module. While `SlashRecord` does not currently embed evidence IDs, evidence can be queried by proposal_id (the slash ID).

**Workflow:**
1. Admin executes `slash_bond()` — returns a slash ID (available via slash history)
2. Admin or others submit evidence via `submit_evidence(proposal_id, hash, ...)`
3. Evidence can be queried with `get_slash_evidence(proposal_id, start, limit)`

See [Evidence Storage](./slashing.md#evidence-storage-issue-1926) in `slashing.md` for endpoint details.
