# Address Validation CLI

First slice: unique **unitless** RQA addresses on streets already validated with `keep`, then auto-save when Property Registry matches exactly (civic + suffix) **and** `geog_changed_entrance_aligned` is true.

If PR↔RQA is farther than 250 m, the match is shown with an OSM editor link at the PR coordinates and must be accepted or rejected. DGEQ, OSM, and ODA are shown for later fill-in and are **not required** to save. Canada Post is optional (paid API). Units and fuzzy PR matching are skipped.

## Save criteria

- **RQA + exact PR (entrance-aligned)**
- Auto-save when PR↔RQA ≤ 250 m
- Confirm when PR↔RQA > 250 m (or distance unknown)
- Already-saved rows stay in the list; `geog` is updated when it is null or differs from the current PR point

## Usage

```bash
# From rust/backend
cargo run --bin address-validator -- --municipality-code 1023

# Paid Canada Post validation of all-source candidates only
cargo run --bin address-validator -- --municipality-code 1023 --canada-post
```

### Options

- `--municipality-code` / `-m`: 1–5 digit municipality code (skips interactive selection)
- `--stop-at-all-addresses` / `-s`: include already saved addresses
- `--start-at <letter>`: start at streets whose specific begins with this letter
- `--confirm <true|false>`: pause after each street (default: true). Matches farther than 250 m are always prompted.
- `--canada-post`: query Canada Post AddressComplete (off by default)

## Prerequisites

1. Street validation completed (`keep`) for the municipality
2. Source data imported (RQA, PR, DGEQ, OSM)
3. Database environment variables configured
4. `CANADA_POST_API_KEY` only if `--canada-post` is set
