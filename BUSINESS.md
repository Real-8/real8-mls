<!--
SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
SPDX-FileCopyrightText: Copyright Contributors to the Real8:MLS
SPDX-License-Identifier: Apache-2.0
-->

# Real8:MLS - Business Requirements & Functionality

> Audience: product owners and business analysts. See [architecture](README.md)
> and [detailed design](DESIGN.md).

## 1. Business Purpose

The board metadata registry. A board declares its feed kind and credential reference; a resource declares classes; a class declares the fields captured from the board's own table metadata.

## 2. Business Scope (What the service Provides)

- A board credential is a secret reference, never an inline credential value; an inline secret is refused.
- A class and its fields are registered in one transaction.
- A resource code never repeats within one board; a class code never repeats within one resource.
- Every table carries forced row-level security on `env_id`.

## 3. Business Capabilities

| Capability | Business rule |
|---|---|
| A board credential is a secret reference | A board credential is a secret reference, never an inline credential value; an inline secret is refused. |
| A class and its fields are registered in one transaction | A class and its fields are registered in one transaction. |
| A resource code never repeats within one board; a class code never repeats within one resource | A resource code never repeats within one board; a class code never repeats within one resource. |
| Every table carries forced row-level security on `env_id` | Every table carries forced row-level security on `env_id`. |

## 4. Business Events (Outbound)

| Event | Fires when |
|---|---|
| `real8:mls:board:registered` | A board is registered or updated |
| `real8:mls:class:registered` | A class and its fields are registered |

## 5. Business Rules & Invariants

- A board credential is a secret reference, never an inline credential value; an inline secret is refused.
- A class and its fields are registered in one transaction.
- A resource code never repeats within one board; a class code never repeats within one resource.
- Every table carries forced row-level security on `env_id`.

## 6. Target-User Roles & Use Cases

| Role | Use case |
|---|---|
| Real estate agent | Reads and updates the records this service owns |
| Operator | Reviews the service's operator page in the console |
| Model operator | Loads the provisioned rows this service reads |

## 7. KPIs / Success Criteria

- A write commits in one transaction with its outbox and audit rows.
- A repeated request with the same key does not create a duplicate.
- Every operator page resolves and reads a served data endpoint.

## 8. Dependencies & Reliance on Other Services

| Dependency | Purpose |
|---|---|
| Sentin8:Auth | Token verification and workload identity |
| Shield | Authorization decisions |
| Sentin8:Bus | Domain events |
| Sentin8:Sys | Audit journal ingest |
| Sentin8:BFF | Ingress for the app and console |

## 9. Acceptance Criteria

- The unit tests pass.
- The router and the OpenAPI document stay in parity.
- Every registered SDUI page resolves and its data endpoint is served.

## 10. Open Business Questions

- See the group [BUSINESS.md](../BUSINESS.md) section 10.
