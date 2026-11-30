# Changelog

All notable changes to Horismos are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html) in its 0.x form: within 0.1.x a
release does not break the documented Python surface (`horismos.__all__`) or the public
Rust API; a breaking change moves to 0.2.0 and is listed here.

## [Unreleased]

### Added

- `DecisionsBridge`, a `text → decisions` bridge for any model on the System One
  protocol Jev speaks: over OpenRouter's Decisions endpoint, TypeSafe's, or any base URL
  and path, with bearer, named-header or no authentication. Rust:
  `horismos_bridges::decisions` behind the new `bridges-decisions` feature
  (`bridges-jev` is now an alias for it). Python: `horismos.bridges.DecisionsBridge` and
  `horismos.bridges.ModelLimits`, compiled in wherever `JevBridge` is.
- Per-model limits (options per `choice`, levels per `score`, questions per call),
  checked before a request is sent, and an optional fallback price. A model with no
  price configured records no cost, with `price_basis` `"unpriced"`, rather than Jev's.
- Call audit metadata records, per question, both the wire's `confidence` and the
  probability of the chosen option (`confidence_sources_by_property`, and
  `selection_confidence_sources` for `rank`), plus OpenRouter's serving `provider` and
  generation id (`response_id`). The confidence the runtime compares is unchanged.

### Changed

- `JevBridge` is the Jev preset of `DecisionsBridge`: the same constructors, trace id,
  limits, fallback price and refusal texts.
- Over OpenRouter, Decisions requests — `JevBridge`'s included — ask for
  zero-data-retention routing (`"provider": {"zdr": true, "data_collection": "deny"}`)
  by default. `with_zdr(false)` in Rust and `zdr=False` on `DecisionsBridge` turn it
  off.
- Decisions requests no longer follow HTTP redirects: a 3xx is a request failure, so a
  note and a key sent in a named header never reach a host the deployment did not
  configure.
- An answer of type `refusal` fails the call as a bridge refusal naming the question,
  instead of as malformed output; a `box` or `locate` answer, which the bridge never
  asks for, is malformed output. Both still take the step's fallback edge.

## [0.1.0] - 2026-11-26

The first stable release: `pip install horismos` resolves to it without `--pre`. It ships
abi3 wheels for CPython 3.11 and newer on Linux x86_64 (glibc 2.17 or newer), Linux
aarch64 (glibc 2.28 or newer), macOS universal2 and Windows x86_64, plus an sdist.

### Included

- Ontology loading with fail-closed BDD verification: completeness, conflicts, dead
  rules, termination and workflow checks, each finding carrying a witness in domain terms.
- A typed World behind the five-check validation gate.
- Forward and backward chaining with truth maintenance and proof trees.
- `horismos.trace/2` traces.
- The workflow engine and the agent loop, with the mock, Jev and OpenRouter bridges
  compiled into the wheel.
- Packaged example ontologies (`horismos.examples`) and `python -m horismos demo`.

### New since 0.1.0a4

- The `horismos[mujoco]` extra (pins `mujoco==3.14.0`) for the repository's MuJoCo
  shield demo (#37).
- The verifier names an unassigned numeric input as "no X assigned" (#43).
- The documentation leads with the Physical AI shield (#39, #40, #41).
- Shield decision-latency benchmarks with recorded runs (#38).
- Pull-request CI runs `make verify` and the strict docs build (#42).

### Not included / known limits

- Not published on crates.io.
- Not a safety-rated component.
- Open security decisions: the redaction default, trace-store encryption hooks, and an
  audit/SBOM release gate.
- CPython 3.15 is untested.

[0.1.0]: https://github.com/horismos-hq/horismos/releases/tag/v0.1.0
