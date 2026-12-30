// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:MLS
// SPDX-License-Identifier: Apache-2.0

//! Axum server setup for Real8:MLS - state binding and routes (`DESIGN.md` §4).

use crate::handlers::{self, AppState};
use axum::routing::{get, post};

/// Build the mls service state from the shell core.
pub async fn build_state(core: sentin8::shell::ServiceCore) -> anyhow::Result<AppState> {
    let config = crate::config::MlsConfig::from_env();
    let workload_registry = match sentin8::auth::workload_registry::WorkloadMap::boot_load(
        "real8:mls",
    )
    .await
    {
        Ok(map) => map,
        Err(error) => {
            tracing::warn!(%error, "mls: workload registry map unavailable at boot - certificate fallback fails closed");
            sentin8::auth::workload_registry::WorkloadMap::boot_load_empty("real8:mls")
        }
    };
    Ok(AppState {
        config: std::sync::Arc::new(config),
        pool: core.pool.clone(),
        policy: core.admin.policy.clone(),
        workload_registry,
    })
}

/// Add mls routes onto the shell router.
pub fn routes(router: axum::Router<AppState>) -> axum::Router<AppState> {
    router
        .route("/v1/health", get(handlers::health))
        .route(
            "/v1/boards",
            get(handlers::list_boards).post(handlers::register_board),
        )
        .route("/v1/boards/{id}", get(handlers::get_board))
        .route(
            "/v1/boards/{id}/resources",
            get(handlers::list_resources).post(handlers::register_resource),
        )
        .route(
            "/v1/resources/{id}/classes",
            get(handlers::list_classes).post(handlers::register_class),
        )
        .route(
            "/v1/classes/{id}/fields",
            get(handlers::list_fields).post(handlers::register_field),
        )
        // Operator surface (SDUI, DESIGN.md §4)
        .route("/v1/admin/ui/{*page}", get(crate::admin_ui::get_admin_ui))
        .route("/v1/admin/overview", get(crate::admin_ui::admin_overview))
        .route(
            "/v1/admin/boards",
            get(crate::admin_ui::admin_boards).post(crate::admin_ui::admin_register_board),
        )
        .route(
            "/v1/admin/boards/seed",
            post(crate::admin_ui::admin_seed_boards),
        )
        .route("/v1/admin/resources", get(crate::admin_ui::admin_resources))
        .route("/v1/admin/classes", get(crate::admin_ui::admin_classes))
        .route("/v1/admin/settings", get(crate::admin_ui::admin_settings))
}
