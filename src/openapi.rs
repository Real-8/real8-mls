// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:MLS
// SPDX-License-Identifier: Apache-2.0

//! OpenAPI document for Real8:MLS.

use crate::admin_ui;
use crate::handlers;
use utoipa::OpenApi;

/// The MLS service's HTTP contract.
#[derive(OpenApi)]
#[openapi(
    paths(
        handlers::health,
        handlers::list_boards,
        handlers::get_board,
        handlers::register_board,
        handlers::list_resources,
        handlers::register_resource,
        handlers::list_classes,
        handlers::register_class,
        handlers::list_fields,
        handlers::register_field,
        admin_ui::get_admin_ui,
        admin_ui::admin_overview,
        admin_ui::admin_boards,
        admin_ui::admin_register_board,
        admin_ui::admin_seed_boards,
        admin_ui::admin_resources,
        admin_ui::admin_classes,
        admin_ui::admin_settings,
    ),
    components(schemas(
        handlers::HealthBuild,
        handlers::BoardView,
        handlers::BoardBody,
        handlers::ResourceView,
        handlers::ResourceBody,
        handlers::ClassView,
        handlers::ClassBody,
        handlers::FieldView,
        handlers::FieldBody,
    )),
    tags(
        (name = "mls", description = "Real8:MLS - board metadata registry"),
        (name = "meta", description = "Liveness"),
        (name = "admin-ui", description = "SDUI admin UI"),
    )
)]
pub struct MlsOpenApi;
