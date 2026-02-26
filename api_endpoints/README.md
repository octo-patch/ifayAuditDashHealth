# Endpoint Summary

This document contains the IFAY platform endpoint summary referenced from the root project README.

## Core

| Method | Path | Description |
|--------|------|-------------|
| GET | `/health` | Service health and current view mode |
| POST | `/score` | Submit input for model inference |
| GET | `/decisions?tenant_id=ID` | List scored decisions |
| GET | `/replay/{id}?tenant_id=ID` | Replay a decision deterministically |
| GET | `/audit/{id}?tenant_id=ID` | Verify a single decision's integrity |
| GET | `/audit/chain?tenant_id=ID` | Full hash-chained audit log |

## Model Management

| Method | Path | Description |
|--------|------|-------------|
| POST | `/models/register` | Register a model + runtime endpoint |
| GET | `/models?tenant_id=ID` | List registered models |
| GET | `/models/{id}/versions?tenant_id=ID` | Model version history |
| PATCH | `/models/{id}/rollout` | Update rollout stage (shadow → canary → full) |

## Connectors

| Method | Path | Description |
|--------|------|-------------|
| GET | `/connectors/templates` | Available connector templates |
| POST | `/connectors/validate` | Validate connector configuration |
| POST | `/connectors/test` | Live health + inference test |
| GET | `/connectors/profiles?tenant_id=ID` | Registered connector profiles |

## Clinical Outcomes & Governance

| Method | Path | Description |
|--------|------|-------------|
| POST | `/outcomes/ingest` | Ingest clinical outcome for a decision |
| POST | `/interventions/ingest` | Record clinician intervention |
| POST | `/governance/access/evaluate` | Evaluate access policy |
| GET | `/governance/reproducibility?tenant_id=ID` | Reproducibility manifest |

## Analytics

| Method | Path | Description |
|--------|------|-------------|
| POST | `/metrics/snapshots/compute` | Compute metric snapshot |
| POST | `/analytics/phase3/compute` | Compute performance and fairness trend snapshot |
| POST | `/analytics/phase4/compute` | Compute operational impact and intervention snapshot |
| POST | `/analytics/phase6/stress/compute` | Compute robustness and stress simulation snapshot |
| GET | `/dashboard/summary?tenant_id=ID` | Dashboard summary statistics |

> Note: endpoint path names retain `phase3`, `phase4`, and `phase6/stress` for backward compatibility, but they map to analytics domains (trend, operational impact, and stress robustness). Their results are surfaced in the desktop **Analytics** page.
