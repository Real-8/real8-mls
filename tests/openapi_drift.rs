// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:MLS
// SPDX-License-Identifier: Apache-2.0

//! Router drift guard.

use sentin8::shell::drift_guard::{assert_openapi_covers_router, served_routes, spec_pairs};

#[tokio::test]
async fn openapi_spec_covers_every_served_route() {
    let router: axum::Router<real8_mls::handlers::AppState> =
        real8_mls::server::routes(axum::Router::new());
    let served = served_routes(&router);
    let pairs =
        spec_pairs(&<real8_mls::openapi::MlsOpenApi as sentin8::openapi::OpenApi>::openapi());
    assert_openapi_covers_router(&served, &pairs, &[]);
}

#[test]
fn registration_declares_mls_service() {
    let reg = real8_mls::registration::service_info();
    assert_eq!(
        reg,
        ("real8:mls", "real8-mls", "/v1/health", "/openapi.json")
    );
}
