<!--
SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
SPDX-FileCopyrightText: Copyright Contributors to the Real8:MLS
SPDX-License-Identifier: Apache-2.0
-->

# Real8:MLS - Detailed Design Document

## 1. Scope & Context

The service owns the `mls` schema of the `real8` database and the `real8:mls` service identity. It owns no platform infrastructure and no other service's tables.

```mermaid
graph TD
    Caller -->|\"user token via BFF\"| Svc[Real8:MLS]
    Svc -->|\"FORCE RLS / mls schema\"| PG[(real8 database)]
    Svc -->|\"outbox / POST /v1/produce\"| Bus[Sentin8:Bus]
    Svc -->|\"POST /v1/audit\"| Sys[Sentin8:Sys]
    Svc -->|\"verify token\"| Auth[Sentin8:Auth]
    Svc -->|\"step-5 policy\"| Shield[Shield]
```

## 2. Runtime Architecture

```mermaid
graph TD
    subgraph Service
        Handle[HTTP handlers] --> State[AppState: config, pool, policy, workload map]
        Handle --> Store[(mls schema)]
        Store --> Outbox[outbox row]
        Store --> Audit[audit journal]
        Admin[SDUI admin surface] --> Store
    end
```

The service boots on `sentin8::shell` and loads the workload registry map for the certificate-fallback identity path. The shield policy engine is the one the shell booted; every handler verifies the identity then evaluates the action.

## 3. Data Model

- `mls.boards` - keyed by `(env_id, code)`; One row per MLS board
- `mls.resources` - keyed by `(env_id, board_id, code)`; Resources declared by a board
- `mls.classes` - keyed by `(env_id, resource_id, code)`; Classes declared by a resource
- `mls.fields` - keyed by `(env_id, class_id, system_name)`; Fields captured for a class

Every table enables and forces row-level security on `env_id`; the handler sets the tenant context on the connection before any statement. The `mls.outbox` and `mls.audit_journal` tables are created by the same `init.sql` and drained by the shell.

## 4. API Surface

| Route | Gate | Notes |
|---|---|---|
| `GET /v1/health` | none | Liveness |
| `GET /v1/boards` | `real8:mls:boards:read` | List boards |
| `GET /v1/boards/{id}` | `real8:mls:boards:read` | Read one board |
| `POST /v1/boards` | `real8:mls:boards:write` | Register or update a board |
| `GET /v1/boards/{id}/resources` | `real8:mls:metadata:read` | List resources of a board |
| `POST /v1/boards/{id}/resources` | `real8:mls:metadata:write` | Register a resource |
| `GET /v1/resources/{id}/classes` | `real8:mls:metadata:read` | List classes of a resource |
| `POST /v1/resources/{id}/classes` | `real8:mls:metadata:write` | Register a class with its fields |
| `GET /v1/classes/{id}/fields` | `real8:mls:metadata:read` | List fields of a class |
| `POST /v1/classes/{id}/fields` | `real8:mls:metadata:write` | Register one field |

The operator surface (`/v1/admin/ui/{*page}` and the admin data routes) reads the same schema; the page path is a wildcard so a two-segment page (`boards/new`) resolves. Emitted events:

| Event | When |
|---|---|
| `real8:mls:board:registered` | A board is registered or updated |
| `real8:mls:class:registered` | A class and its fields are registered |

A form select publishes its option list alongside the field: the boards form
carries the `feed_kind` options (`rets`, `ddf`), so the operator can set a board's
feed through the console and the option list is the contract between form and
record.

## 5. Cross-Cutting Concerns

### Authentication and authorization

Every handler verifies the bearer token (or the certificate workload identity) then evaluates the Shield action. The scope names are `real8:mls:*`.

### Tenant resolution and RLS

The handler resolves `env_id` from the verified identity, opens a transaction, and calls `sentin8_set_tenant_context` before any statement.

### Idempotency

A write is keyed by the entity's natural key; a repeated request with the same facts returns the existing row. The outbox writes in the same transaction.

### Audit journaling

A mutation writes an audit event in the same transaction. The shell pushes pending journal rows to `Sentin8:Sys` and retries on failure.

### Health and readiness

`/v1/health` returns status, service name, version and build hash.

## 6. Failure Modes & Recovery

| Situation | Behavior |
|---|---|
| Bus outage | The outbox row persists and the relay retries |
| Sys audit outage | Journal rows persist and the push loop retries |
| Database outage | The transaction rolls back; the handler returns 500 |
| Missing registry row | The handler refuses or reports the absence, never a fabricated value |

## 7. Concurrency & Performance Model

Reads are bounded by a limit on the list routes; writes are single-transaction. No handler calls another service on the request path.

## 8. Invariants, Insecure-Defaults Rejected, Unsafe Rationale

- A board credential is a secret reference, never an inline credential value; an inline secret is refused.
- A class and its fields are registered in one transaction.
- A resource code never repeats within one board; a class code never repeats within one resource.
- Every table carries forced row-level security on `env_id`.

No `unsafe` code exists; the build forbids it.

## 9. Testing Strategy

- Unit tests pin the pure validation rules.
- Contract tests pin the SDUI surface and router-spec parity.
- The end-to-end suite drives the BFF proxy only.

## 10. Open Questions

- See the group [DESIGN.md](../DESIGN.md) section 10.
