<!--
SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
SPDX-FileCopyrightText: Copyright Contributors to the Real8:MLS
SPDX-License-Identifier: Apache-2.0
-->

# Real8:MLS - board metadata registry

[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)

## 1. Summary

The board metadata registry. A board declares its feed kind and credential reference; a resource declares classes; a class declares the fields captured from the board's own table metadata.

## 2. Motivation

Real estate data arrives from many boards in many shapes. The MLS service owns one piece of that data behind one schema and one PostgreSQL role, so a board is a registry row, a model is a provisioned row, and a place is a shared index rather than something every feature recomputes.

## 3. Architecture & High-Level Design

```mermaid
graph TD
    subgraph platform[\"Sentin8 platform\"]
        AUTH[\"Sentin8:Auth\"]
        SHIELD[\"Shield\"]
        BUS[\"Sentin8:Bus\"]
        SYS[\"Sentin8:Sys\"]
        BFF[\"Sentin8:BFF /proxy/real8-mls/*\"]
    end
    subgraph real8[\"real8 vertical\"]
        SVC[\"Real8:MLS\"]
        PEER[\"other real8 services\"]
    end
    PG[(real8 database, schema mls)]
    BFF -->|\"user token\"| SVC
    SVC <-->|\"FORCE RLS / mls schema\"| PG
    SVC -->|\"verify token\"| AUTH
    SVC -->|\"step-5 policy\"| SHIELD
    SVC -->|\"outbox relay / POST /v1/produce\"| BUS
    SVC -->|\"M2M / POST /v1/audit\"| SYS
    PEER -->|\"events\"| BUS
    BUS -->|\"events\"| PEER
```

The service runs as the `real8-mls` binary on the Sentin8 shell. It exposes its public routes and its SDUI operator surface over the `mls` schema. [DESIGN.md](DESIGN.md) documents the schema, the routes, the registration and the recovery behavior.

## 4. Key Traits and Data Structures

- `mls.boards` - keyed by `(env_id, code)`; One row per MLS board
- `mls.resources` - keyed by `(env_id, board_id, code)`; Resources declared by a board
- `mls.classes` - keyed by `(env_id, resource_id, code)`; Classes declared by a resource
- `mls.fields` - keyed by `(env_id, class_id, system_name)`; Fields captured for a class

## 5. Rationale, Trade-offs, and Alternatives

- **One schema and one role per service.** Cross-schema writes never happen; a change is a row plus its owner API or the Bus event.
- **Operator-provisioned rows over code constants.** A board, a regression prefix or a detector is a row an operator loads; a new one is data, not a release.
- **Outbox-first events.** The event row commits in the same transaction as the domain change; a Bus outage delays delivery but never loses it.
- **Rejected:** sharing one schema across services, geocoding or recomputing on the request path, storing credentials as values, and treating a missing row as a zero or default answer.

## 6. Internal Implementation & Invariants

- A board credential is a secret reference, never an inline credential value; an inline secret is refused.
- A class and its fields are registered in one transaction.
- A resource code never repeats within one board; a class code never repeats within one resource.
- Every table carries forced row-level security on `env_id`.

## 7. Unresolved Questions / Future Designs

- See the group [DESIGN.md](../DESIGN.md) section 10 and the vertical [BUSINESS.md](../BUSINESS.md) section 10.

## Full documentation

See [architecture](README.md), [detailed design](DESIGN.md), [business requirements](BUSINESS.md), [product](PRODUCT.md) and the [security model](SECURITY.md).
