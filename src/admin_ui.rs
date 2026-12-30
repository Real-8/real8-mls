// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:MLS
// SPDX-License-Identifier: Apache-2.0

//! Real8:MLS operator surface - SDUI page and data definitions (`DESIGN.md`
//! §4).

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use sentin8::sdui::page::{AdminPage, AdminUiPage};
use sentin8::sdui::response::AdminUiResponse;
use sentin8::sdui::widget::{
    FormFieldOption, FormFieldType, FormMethod, SduiWidget, TextAlign, WidgetCard,
    WidgetDataTable, WidgetDataTableColumn, WidgetForm, WidgetFormField, WidgetText,
    WidgetTextType,
};
use sqlx::Row;
use uuid::Uuid;

use crate::handlers::AppState;

/// Scopes that may open the MLS operator surface.
const READ_SCOPES: &[&str] = &["real8:mls:boards:read", "real8:mls:metadata:read"];

/// Authorize any one of the given Shield actions after identity verification.
async fn authorize_any(
    state: &AppState,
    headers: &HeaderMap,
    actions: &[&str],
) -> Result<crate::auth::AuthContext, (StatusCode, String)> {
    let a = crate::auth::verify(&state.workload_registry, &state.config, headers).await?;
    let mut last = None;
    for action in actions {
        match crate::policy::require(
            &state.policy,
            &a,
            headers,
            sentin8::shield::EvalTarget::new(*action),
        )
        .await
        {
            Ok(_) => return Ok(a),
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or((
        StatusCode::FORBIDDEN,
        "missing a real8:mls read scope".into(),
    )))
}

fn db_err() -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, "database error".into())
}

async fn set_tenant_context(
    conn: &mut sqlx::PgConnection,
    env_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT sentin8_set_tenant_context($1)")
        .bind(env_id)
        .execute(conn)
        .await
        .map(|_| ())
}

fn text_value(value: &serde_json::Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn bool_value(value: &serde_json::Value) -> Option<bool> {
    value
        .as_bool()
        .or_else(|| value.as_str().and_then(|s| s.trim().parse::<bool>().ok()))
}

fn col(key: &str, label: &str, sortable: bool) -> WidgetDataTableColumn {
    WidgetDataTableColumn {
        key: key.into(),
        label: label.into(),
        sortable,
        width: None,
        format: None,
    }
}

fn table(columns: Vec<WidgetDataTableColumn>, endpoint: &str, empty: &str) -> SduiWidget {
    SduiWidget::DataTable(WidgetDataTable {
        columns,
        data_endpoint: endpoint.into(),
        sortable: true,
        filterable: true,
        page_size: 50,
        empty_message: Some(empty.into()),
        row_link: None,
        row_actions: vec![],
    })
}

fn card(title: &str, body: &str) -> SduiWidget {
    SduiWidget::Card(WidgetCard {
        title: Some(title.into()),
        subtitle: None,
        children: vec![SduiWidget::Text(WidgetText {
            text: body.into(),
            text_type: WidgetTextType::Body,
            align: TextAlign::Left,
            max_lines: None,
        })],
        actions: vec![],
    })
}

fn form_field(
    key: &str,
    label: &str,
    field_type: FormFieldType,
    required: bool,
    placeholder: Option<&str>,
    help_text: Option<&str>,
) -> WidgetFormField {
    WidgetFormField {
        key: key.into(),
        label: label.into(),
        field_type,
        required,
        placeholder: placeholder.map(Into::into),
        default_value: None,
        options: None,
        validation: None,
        width: None,
        help_text: help_text.map(Into::into),
        visible_if: None,
    }
}

/// A form field carrying select options.
fn form_field_with_options(
    key: &str,
    label: &str,
    field_type: FormFieldType,
    required: bool,
    placeholder: Option<&str>,
    help_text: Option<&str>,
    options: Vec<FormFieldOption>,
) -> WidgetFormField {
    WidgetFormField {
        options: Some(options),
        ..form_field(key, label, field_type, required, placeholder, help_text)
    }
}

/// The feed kinds a board may declare (`DESIGN.md` §3).
fn feed_kind_options() -> Vec<FormFieldOption> {
    vec![
        FormFieldOption {
            value: "rets".into(),
            label: "RETS".into(),
        },
        FormFieldOption {
            value: "ddf".into(),
            label: "DDF".into(),
        },
    ]
}

/// Resolve one admin page definition, or `None` for an unknown route.
///
/// Pure: no state, no authentication. The handler authorizes and then calls
/// this; the contract test asserts every registered page resolves.
pub fn page_definition(page: &str) -> Option<AdminUiPage> {
    match page {
        "overview" => Some(
            AdminPage::new("MLS Overview")
                .widget(card(
                    "Board metadata registry",
                    "Real8:MLS keeps the board metadata tree every listing normalizes \
                 against: a board declares its feed kind and credential reference, a \
                 resource declares classes, and a class declares the fields captured from \
                 the board's own table metadata.",
                ))
                .widget(table(
                    vec![col("metric", "Metric", true), col("value", "Value", true)],
                    "/overview",
                    "No board activity yet.",
                ))
                .build(),
        ),
        "boards" => Some(
            AdminPage::new("Boards")
                .widget(card(
                    "Registered boards",
                    "A board is a registry row: code, feed kind, feed URL and the secret \
                 reference of its credential. The credential value is never stored or shown. \
                 A repeat registration with the same code updates the board and publishes \
                 a registration event.",
                ))
                .widget(table(
                    vec![
                        col("code", "Code", true),
                        col("name", "Name", true),
                        col("feed_kind", "Feed", true),
                        col("active", "Active", true),
                        col("credential_ref", "Credential reference", false),
                    ],
                    "/boards",
                    "No boards registered yet.",
                ))
                .build(),
        ),
        "boards/new" => Some(
            AdminPage::new("Register Board")
                .widget(card(
                    "Board entry",
                    "Register an MLS board. The credential is a secret reference, never a \
                 credential value; the service refuses an inline secret.",
                ))
                .widget(SduiWidget::Form(WidgetForm {
                    fields: vec![
                        form_field(
                            "code",
                            "Board code",
                            FormFieldType::Text,
                            true,
                            Some("T"),
                            Some("the prefix used in listing indices"),
                        ),
                        form_field(
                            "name",
                            "Board name",
                            FormFieldType::Text,
                            true,
                            Some("Toronto"),
                            None,
                        ),
                        form_field_with_options(
                            "feed_kind",
                            "Feed kind",
                            FormFieldType::Select,
                            true,
                            Some("rets"),
                            Some("rets or ddf"),
                            feed_kind_options(),
                        ),
                        form_field(
                            "feed_url",
                            "Feed URL",
                            FormFieldType::Text,
                            false,
                            None,
                            None,
                        ),
                        form_field(
                            "credential_ref",
                            "Credential reference",
                            FormFieldType::Text,
                            false,
                            Some("backend://boards/toronto"),
                            Some("a secret reference, never a credential value"),
                        ),
                        form_field("active", "Active", FormFieldType::Toggle, false, None, None),
                    ],
                    submit_endpoint: "/v1/admin/boards".into(),
                    submit_label: "Register board".into(),
                    cancel_label: "Cancel".into(),
                    method: FormMethod::Post,
                }))
                .build(),
        ),
        "resources" => Some(
            AdminPage::new("Resources")
                .widget(card(
                    "Board resources",
                    "A resource belongs to one board and declares the classes the board \
                 publishes. A class registered without its fields is metadata the listings \
                 cannot normalize against.",
                ))
                .widget(table(
                    vec![
                        col("board_code", "Board", true),
                        col("code", "Resource", true),
                        col("active", "Active", true),
                    ],
                    "/resources",
                    "No resources registered yet.",
                ))
                .build(),
        ),
        "classes" => Some(
            AdminPage::new("Classes")
                .widget(table(
                    vec![
                        col("resource_code", "Resource", true),
                        col("code", "Class", true),
                        col("fields", "Fields", true),
                        col("active", "Active", true),
                    ],
                    "/classes",
                    "No classes registered yet.",
                ))
                .build(),
        ),
        "settings" => Some(
            AdminPage::new("MLS Settings")
                .widget(card(
                    "Board posture",
                    "Board credentials and feed accounts are secret references resolved at \
                 call time. A class and its fields are captured in one transaction.",
                ))
                .widget(table(
                    vec![col("key", "Setting", true), col("value", "Value", false)],
                    "/settings",
                    "No settings.",
                ))
                .build(),
        ),
        _ => None,
    }
}

/// `GET /v1/admin/ui/{page}` - SDUI page definitions for the MLS surface.
///
/// # Errors
/// Returns `403` when the caller holds no MLS read scope and `404` for an
/// unknown page route.
#[utoipa::path(
    get,
    path = "/v1/admin/ui/{page}",
    params(("page" = String, Path, description = "Admin UI page route")),
    responses(
        (status = 200, description = "SDUI page definition", body = sentin8::sdui::AdminUiResponse),
        (status = 403, description = "Caller lacks a real8:mls read scope"),
        (status = 404, description = "Unknown page")
    ),
    security(("real8:mls:boards:read" = [])),
    tag = "admin-ui"
)]
pub async fn get_admin_ui(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(page): Path<String>,
) -> Result<Json<AdminUiResponse>, (StatusCode, String)> {
    let _ = authorize_any(&state, &headers, READ_SCOPES).await?;
    let Some(def) = page_definition(&page) else {
        return Err((
            StatusCode::NOT_FOUND,
            format!("Unknown admin UI page: {page}"),
        ));
    };
    Ok(Json(AdminUiResponse::page(def)))
}

/// `GET /v1/admin/overview` - the MLS counters.
#[utoipa::path(
    get,
    path = "/v1/admin/overview",
    responses(
        (status = 200, description = "Overview metrics"),
        (status = 403, description = "Caller lacks a real8:mls read scope")
    ),
    security(("real8:mls:boards:read" = [])),
    tag = "admin-ui"
)]
pub async fn admin_overview(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, READ_SCOPES).await?;
    let env_id = a.env_id();
    let mut conn = state.pool.begin().await.map_err(|_| db_err())?;
    set_tenant_context(&mut conn, env_id)
        .await
        .map_err(|_| db_err())?;
    let metrics: Vec<(&str, &str)> = vec![
        (
            "Boards",
            "SELECT count(*)::BIGINT FROM mls.boards WHERE env_id = $1",
        ),
        (
            "Active boards",
            "SELECT count(*)::BIGINT FROM mls.boards WHERE env_id = $1 AND active",
        ),
        (
            "Resources",
            "SELECT count(*)::BIGINT FROM mls.resources WHERE env_id = $1",
        ),
        (
            "Classes",
            "SELECT count(*)::BIGINT FROM mls.classes WHERE env_id = $1",
        ),
        (
            "Fields",
            "SELECT count(*)::BIGINT FROM mls.fields WHERE env_id = $1",
        ),
    ];
    let mut rows = Vec::with_capacity(metrics.len());
    for (metric, sql) in metrics {
        let value: i64 = sqlx::query_scalar(sql)
            .bind(env_id)
            .fetch_one(&mut *conn)
            .await
            .map_err(|_| db_err())?;
        rows.push(serde_json::json!({ "id": metric, "metric": metric, "value": value }));
    }
    conn.commit().await.map_err(|_| db_err())?;
    Ok(Json(serde_json::Value::Array(rows)))
}

/// `GET /v1/admin/boards` - the board rows.
#[utoipa::path(
    get,
    path = "/v1/admin/boards",
    responses(
        (status = 200, description = "Boards"),
        (status = 403, description = "Caller lacks a real8:mls read scope")
    ),
    security(("real8:mls:boards:read" = [])),
    tag = "admin-ui"
)]
pub async fn admin_boards(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, READ_SCOPES).await?;
    let env_id = a.env_id();
    let mut conn = state.pool.begin().await.map_err(|_| db_err())?;
    set_tenant_context(&mut conn, env_id)
        .await
        .map_err(|_| db_err())?;
    let rows = sqlx::query(
        "SELECT id, code, name, feed_kind, active, credential_ref FROM mls.boards \
         WHERE env_id = $1 ORDER BY name LIMIT 200",
    )
    .bind(env_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| db_err())?;
    conn.commit().await.map_err(|_| db_err())?;
    let out: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            let id: Uuid = row.get("id");
            serde_json::json!({
                "id": id.to_string(),
                "code": row.get::<String, _>("code"),
                "name": row.get::<String, _>("name"),
                "feed_kind": row.get::<String, _>("feed_kind"),
                "active": row.get::<bool, _>("active"),
                "credential_ref": row.get::<String, _>("credential_ref"),
            })
        })
        .collect();
    Ok(Json(serde_json::Value::Array(out)))
}

/// `POST /v1/admin/boards` - register a board from the SDUI form.
#[utoipa::path(
    post,
    path = "/v1/admin/boards",
    request_body = serde_json::Value,
    responses(
        (status = 200, description = "Redirect to boards"),
        (status = 400, description = "Invalid form input"),
        (status = 403, description = "Caller lacks real8:mls:boards:write")
    ),
    security(("real8:mls:boards:write" = [])),
    tag = "admin-ui"
)]
pub async fn admin_register_board(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<AdminUiResponse>, (StatusCode, String)> {
    let _ = authorize_any(&state, &headers, &["real8:mls:boards:write"]).await?;
    let request = crate::handlers::BoardBody {
        code: text_value(&body["code"])
            .ok_or_else(|| (StatusCode::BAD_REQUEST, "code is required".to_string()))?,
        name: text_value(&body["name"])
            .ok_or_else(|| (StatusCode::BAD_REQUEST, "name is required".to_string()))?,
        feed_kind: text_value(&body["feed_kind"])
            .ok_or_else(|| (StatusCode::BAD_REQUEST, "feed_kind is required".to_string()))?,
        feed_url: text_value(&body["feed_url"]),
        credential_ref: text_value(&body["credential_ref"]),
        active: bool_value(&body["active"]),
    };
    let _ = crate::handlers::register_board(State(state), headers, Json(request)).await?;
    Ok(Json(AdminUiResponse::redirect("boards")))
}

/// `POST /v1/admin/boards/seed` - apply the embedded board profile.
///
/// Idempotent: a board already registered is left untouched.
#[utoipa::path(
    post,
    path = "/v1/admin/boards/seed",
    request_body = serde_json::Value,
    responses(
        (status = 200, description = "Redirect to boards"),
        (status = 403, description = "Caller lacks real8:mls:boards:write")
    ),
    security(("real8:mls:boards:write" = [])),
    tag = "admin-ui"
)]
pub async fn admin_seed_boards(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(_body): Json<serde_json::Value>,
) -> Result<Json<AdminUiResponse>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, &["real8:mls:boards:write"]).await?;
    let profile = crate::seed::profile().map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let mut conn = state.pool.begin().await.map_err(|_| db_err())?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(|_| db_err())?;
    for board in &profile.boards {
        let row = sqlx::query(
            "INSERT INTO mls.boards (env_id, code, name, feed_kind, feed_url, credential_ref, active) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             ON CONFLICT (env_id, code) DO NOTHING \
             RETURNING id",
        )
        .bind(a.env_id())
        .bind(&board.code)
        .bind(&board.name)
        .bind(&board.feed_kind)
        .bind(&board.feed_url)
        .bind(&board.credential_ref)
        .bind(board.active)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|_| db_err())?;
        let Some(row) = row else {
            continue;
        };
        let board_id: Uuid = row.get("id");
        for resource in &board.resources {
            let resource_row = sqlx::query(
                "INSERT INTO mls.resources (env_id, board_id, code, active) \
                 VALUES ($1, $2, $3, true) \
                 ON CONFLICT (env_id, board_id, code) DO UPDATE SET active = true \
                 RETURNING id",
            )
            .bind(a.env_id())
            .bind(board_id)
            .bind(&resource.code)
            .fetch_one(&mut *conn)
            .await
            .map_err(|_| db_err())?;
            let resource_id: Uuid = resource_row.get("id");
            for class in &resource.classes {
                let class_row = sqlx::query(
                    "INSERT INTO mls.classes (env_id, resource_id, code, active) \
                     VALUES ($1, $2, $3, true) \
                     ON CONFLICT (env_id, resource_id, code) DO UPDATE SET active = true \
                     RETURNING id",
                )
                .bind(a.env_id())
                .bind(resource_id)
                .bind(&class.code)
                .fetch_one(&mut *conn)
                .await
                .map_err(|_| db_err())?;
                let class_id: Uuid = class_row.get("id");
                for field in &class.fields {
                    sqlx::query(
                        "INSERT INTO mls.fields \
                         (env_id, class_id, system_name, standard_name, visible_name, field_type, repeating) \
                         VALUES ($1, $2, $3, $4, $5, $6, $7) \
                         ON CONFLICT (env_id, class_id, system_name) DO NOTHING",
                    )
                    .bind(a.env_id())
                    .bind(class_id)
                    .bind(&field.system_name)
                    .bind(field.standard_name.as_str())
                    .bind(field.visible_name.as_str())
                    .bind(field.field_type.as_str())
                    .bind(field.repeating)
                    .execute(&mut *conn)
                    .await
                    .map_err(|_| db_err())?;
                }
            }
        }
    }
    conn.commit().await.map_err(|_| db_err())?;
    Ok(Json(AdminUiResponse::redirect("boards")))
}

/// `GET /v1/admin/resources` - the resource rows.
#[utoipa::path(
    get,
    path = "/v1/admin/resources",
    responses(
        (status = 200, description = "Resources"),
        (status = 403, description = "Caller lacks a real8:mls read scope")
    ),
    security(("real8:mls:metadata:read" = [])),
    tag = "admin-ui"
)]
pub async fn admin_resources(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, READ_SCOPES).await?;
    let env_id = a.env_id();
    let mut conn = state.pool.begin().await.map_err(|_| db_err())?;
    set_tenant_context(&mut conn, env_id)
        .await
        .map_err(|_| db_err())?;
    let rows = sqlx::query(
        "SELECT r.id, r.code, r.active, b.code AS board_code \
         FROM mls.resources r JOIN mls.boards b ON b.id = r.board_id \
         WHERE r.env_id = $1 ORDER BY b.code, r.code LIMIT 200",
    )
    .bind(env_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| db_err())?;
    conn.commit().await.map_err(|_| db_err())?;
    let out: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            let id: Uuid = row.get("id");
            serde_json::json!({
                "id": id.to_string(),
                "board_code": row.get::<String, _>("board_code"),
                "code": row.get::<String, _>("code"),
                "active": row.get::<bool, _>("active"),
            })
        })
        .collect();
    Ok(Json(serde_json::Value::Array(out)))
}

/// `GET /v1/admin/classes` - the class rows.
#[utoipa::path(
    get,
    path = "/v1/admin/classes",
    responses(
        (status = 200, description = "Classes"),
        (status = 403, description = "Caller lacks a real8:mls read scope")
    ),
    security(("real8:mls:metadata:read" = [])),
    tag = "admin-ui"
)]
pub async fn admin_classes(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, READ_SCOPES).await?;
    let env_id = a.env_id();
    let mut conn = state.pool.begin().await.map_err(|_| db_err())?;
    set_tenant_context(&mut conn, env_id)
        .await
        .map_err(|_| db_err())?;
    let rows = sqlx::query(
        "SELECT c.id, c.code, c.active, r.code AS resource_code, \
                (SELECT count(*)::BIGINT FROM mls.fields f \
                 WHERE f.env_id = c.env_id AND f.class_id = c.id) AS fields \
         FROM mls.classes c JOIN mls.resources r ON r.id = c.resource_id \
         WHERE c.env_id = $1 ORDER BY r.code, c.code LIMIT 200",
    )
    .bind(env_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(|_| db_err())?;
    conn.commit().await.map_err(|_| db_err())?;
    let out: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            let id: Uuid = row.get("id");
            serde_json::json!({
                "id": id.to_string(),
                "resource_code": row.get::<String, _>("resource_code"),
                "code": row.get::<String, _>("code"),
                "fields": row.get::<i64, _>("fields"),
                "active": row.get::<bool, _>("active"),
            })
        })
        .collect();
    Ok(Json(serde_json::Value::Array(out)))
}

/// `GET /v1/admin/settings` - the MLS posture rows.
#[utoipa::path(
    get,
    path = "/v1/admin/settings",
    responses(
        (status = 200, description = "Settings"),
        (status = 403, description = "Caller lacks a real8:mls read scope")
    ),
    security(("real8:mls:boards:read" = [])),
    tag = "admin-ui"
)]
pub async fn admin_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let a = authorize_any(&state, &headers, READ_SCOPES).await?;
    let rows = vec![
        serde_json::json!({
            "id": "environment",
            "key": "Environment",
            "value": a.env_id().to_string(),
        }),
        serde_json::json!({
            "id": "credential",
            "key": "Board credential",
            "value": "secret reference only - the credential value is never stored",
        }),
        serde_json::json!({
            "id": "capture",
            "key": "Class capture",
            "value": "a class and its fields are registered in one transaction",
        }),
    ];
    Ok(Json(serde_json::Value::Array(rows)))
}
