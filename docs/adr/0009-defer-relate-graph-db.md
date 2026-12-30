# 0009. Defer Relate graph database until needed

- Status: Accepted
- Date: 2026-12-30
- Deciders: Dominique Broeglin, Kaveh
- Requirements: NFR-SIMPLE-01

## Context

If we store graphs, we would use [Relate](https://github.com/relatedb/relate). Today, graph-like data (skill prerequisites, exercise prerequisites) is small and fits in front matter.

## Decision

Do not add Relate now. Represent relations as ID lists in Markdown/YAML front matter and build in-memory graphs at load time.

Adopt Relate (new ADR) when any of these triggers is met:

1. A feature needs multi-hop or pattern queries that are awkward in memory (e.g. learning-path search across several packs with constraints).
2. Graph size makes load-time reconstruction slow (> 1 s, see NFR-PERF-01) or memory-heavy.
3. We need persistent, incrementally updated graph state (e.g. knowledge graph built from learner activity and enrichments across packs).
4. Cross-pack linking or synced multi-learner graphs need a query language.

## Consequences

- One fewer moving part; content stays plain files.
- Graph algorithms (topological order, reachability) are written in Rust over in-memory structures, behind an interface that a Relate backend could implement later.

## Alternatives considered

- **Adopt Relate now** — no current query need; adds a component.
