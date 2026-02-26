# Kernel Operations

The IFAY kernel uses two layers of algebraically governed operations that together produce auditable, deterministically replayable decision records.

## Local Operations (per-container)

Local operations are fine-grained state transitions executed inside individual IFA containers. The native C++ layer implements **160+ operation types** organized into families:

| Family | Op Codes | Examples |
|--------|----------|---------|
| Bitwise | 0–15 | XOR, rotate, Gray encode/decode, bit-reverse |
| Arithmetic | 16–31 | Add, sub, mul, saturating arithmetic, LERP |
| Trigonometric | 32–47 | Sin, cos, tanh, phase shift, angle wrap |
| Exponential | 48–63 | Exp, log, sqrt, sigmoid, logistic growth |
| Linear Algebra | 64–79 | Matrix proxy ops, dot product, SVD step |
| Graph | 80–95 | Message passing, attention weight, Laplacian |
| Statistical | 96+ | CDF, quantile, entropy, KL divergence |

Every local operation passes an **ABI contract check** verifying closure, determinism, and bounded state before execution.

## Global Operations (program-wide)

Global operations modulate how all local transitions behave across the entire timestep:

| Operator | Code | Purpose |
|----------|------|---------|
| Derivative | 0 | Change-tracking / differentiation mode |
| Integration | 1 | Accumulation / aggregation mode |
| **Persistence** | **2** | **Durable state writes (default)** |
| RelationalMap | 3 | Cross-container relational view updates |

## Audit Chain

Every scored decision produces:

```mermaid
flowchart TD
    REQ["Score Request"] --> GOV["Global Op resolved\n+ ABI contract check"]
    REQ --> COMPILE["Local Ops compiled\n→ per-container plans"]
    COMPILE --> ABI["ABI contract check\nper operation"]
    ABI --> EXEC["Container timestep\nexecution → new states"]
    EXEC --> TEMPORAL["TemporalEvent recorded\nin temporal memory"]
    REQ --> DECISION["DecisionRecord persisted\n(local + global metadata)"]
    REQ --> HASH["Hash-chained audit event\nSHA-256(seq + prev_hash + payload_hash)"]
    HASH --> CHAIN["GENESIS → hash₁ → hash₂ → hash₃ → …"]

    style REQ fill:#4f46e5,color:#fff
    style CHAIN fill:#059669,color:#fff
```

The control plane's `replay_window(from_ts, to_ts)` replays the exact container transitions, enabling **deterministic verification** of any past decision.
