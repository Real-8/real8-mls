<!--
SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
SPDX-FileCopyrightText: Copyright Contributors to the Real8:MLS
SPDX-License-Identifier: Apache-2.0
-->

# Real8:MLS - board metadata registry

The board metadata registry. A board declares its feed kind and credential reference; a resource declares classes; a class declares the fields captured from the board's own table metadata.

## Use cases

- A board credential is a secret reference, never an inline credential value; an inline secret is refused.
- A class and its fields are registered in one transaction.
- A resource code never repeats within one board; a class code never repeats within one resource.
- Every table carries forced row-level security on `env_id`.

## Full documentation

See [architecture](README.md), [detailed design](DESIGN.md), [business
requirements](BUSINESS.md) and the [security model](SECURITY.md).
