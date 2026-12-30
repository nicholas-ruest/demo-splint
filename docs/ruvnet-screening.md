# Ruvnet screening, 2026-12-29

Source list: 209 public, non-fork, non-archived repositories under `ruvnet`. Names and descriptions
of all were read; the ones below were then checked (licence file, head commit, code). This is not a
code audit of all 209. Rotation was read from the success ledger (10 most recent successes).

| Project | Head checked | Licence | Finding | Result |
|---|---|---|---|---|
| [site-harness](https://github.com/ruvnet/site-harness) | `80a4bef8` | MIT | Pure endpoint inventory of a network capture | **Selected** |
| [metaharness](https://github.com/ruvnet/metaharness) | `206c837c` | MIT | Dependency-free value-aware secret redaction | **Selected** |
| [RuCelium](https://github.com/ruvnet/RuCelium) | `da9794bf` | MIT | `rucelium-notary` Merkle tree with inclusion proofs, on crates.io | **Selected** |
| [auto-browser](https://github.com/ruvnet/auto-browser) | `a3839bd1` | MIT | Fetch accepts https only; extraction runs with JavaScript off. It cannot replay a folder export | No |
| [worldgraph](https://github.com/ruvnet/worldgraph) | `48465cc6` | MIT / Apache-2.0 | Node types are rooms, walls and sensors | No |
| [rvm](https://github.com/ruvnet/rvm) | `257d0b73` | no licence file | Excluded on licence | No |
| [Polymath](https://github.com/ruvnet/Polymath) | `2d89264b` | MIT | Mathematical certificates; depends on `autogenous` and RuVector, both cooling down | No |
| [rultra](https://github.com/ruvnet/rultra) | `03e4a7e0` | MIT | Witness chain events are sensor and mutation events | No |
| [ruflo](https://github.com/ruvnet/ruflo) `aidefence` | n/a (npm 3.2.2) | MIT | Real PII patterns, but ruflo source was the frontier basis of the 2026-12-23 success | No |
| [agentic-flow](https://github.com/ruvnet/agentic-flow) | `5b23c747` | no root licence file | Excluded on licence | No |

Not used because of cooldown: RuVector, bmssp, rvQR, autogenous, midstream, sublinear-time-solver,
ruv-FANN, RuView, ruGraph, rufield, FACT, QuDAG, Rash and the others in the last 10 successes.
RuCelium's repository also carries copies of `rufield` crates; none is used here.

Other slots of the same night considered RuCelium and metaharness; none of them qualified as a
success, so neither is in cooldown.
