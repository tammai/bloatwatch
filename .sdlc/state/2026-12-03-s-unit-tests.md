# 2026-12-03-s-unit-tests
Status: done
Process: 3
Track: S   (footprint: 2 files)
Risk: low
Top model: opus
Base: 1a15dd9
Owner: tammai.it@gmail.com
Tool: claude-code
Verified: 1a15dd9 tree 8fde3c4d8eb137ca6446a5723f6612f8d2e93907
Current: Stage 4 – Ship

## Tasks
1. **Extract matching_pids, collect_group, level_for from Sampler::stats_for and unit-test them; add regression tests for fmt_mem and config parsing** — AC-001 AC-002 AC-003
   - Files: `src/monitor.rs`, `src/config.rs`

## Public Surface
- none

## Gate log
- 2026-12-03 Stage 1: pass
- 2026-12-03 Stage 2: pass — no review: low risk, no trigger fired

## Deviations
-

## Open questions
-
