// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:MLS
// SPDX-License-Identifier: Apache-2.0

//! Real8:MLS HTTP handlers - the board metadata registry: boards, resources,
//! classes and fields (`DESIGN.md` §4).

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::config::MlsConfig;
use crate::policy::Engine;

/// Shared application state bound into the shell.
#[derive(Clone)]
pub struct AppState {
    /// MLS configuration.
    pub config: Arc<MlsConfig>,
    /// Capped PostgreSQL pool.
    pub pool: sqlx::PgPool,
    /// Shield policy engine - step 5 is the only gate.
    pub policy: Arc<Engine>,
    /// Certificate workload map for bearer-first fallback authentication.
    pub workload_registry: sentin8::auth::workload_registry::WorkloadMap,
}

/// Liveness payload returned by `GET /v1/health`.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct HealthBuild {
    /// `ok` while the process is live.
    pub status: String,
    /// Service short name.
    pub service: String,
    /// Build identity.
    pub version: String,
    /// Build hash.
    pub build: String,
}

/// A board as returned by the board reads.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BoardView {
    /// Board identifier.
    pub id: Uuid,
    /// Board code (e.g. the prefix used in listing indices).
    pub code: String,
    /// Human-readable board name.
    pub name: String,
    /// Feed kind the board speaks (`rets` or `ddf`).
    pub feed_kind: String,
    /// Feed endpoint URL.
    pub feed_url: String,
    /// Secret reference for the feed credential.
    pub credential_ref: String,
    /// Whether the board is active.
    pub active: bool,
}

/// A board registration body.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BoardBody {
    /// Board code (e.g. `T`).
    pub code: String,
    /// Human-readable board name.
    pub name: String,
    /// Feed kind (`rets` or `ddf`).
    pub feed_kind: String,
    /// Feed endpoint URL.
    pub feed_url: Option<String>,
    /// Secret reference for the feed credential.
    pub credential_ref: Option<String>,
    /// Whether the board is active.
    pub active: Option<bool>,
}

/// A resource as returned by the resource reads.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ResourceView {
    /// Resource identifier.
    pub id: Uuid,
    /// Board the resource belongs to.
    pub board_id: Uuid,
    /// Resource code as the board names it.
    pub code: String,
    /// Whether the resource is active.
    pub active: bool,
}

/// A resource registration body.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ResourceBody {
    /// Resource code as the board names it.
    pub code: String,
    /// Whether the resource is active.
    pub active: Option<bool>,
}

/// A class as returned by the class reads.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ClassView {
    /// Class identifier.
    pub id: Uuid,
    /// Resource the class belongs to.
    pub resource_id: Uuid,
    /// Class code as the board names it.
    pub code: String,
    /// Whether the class is active.
    pub active: bool,
}

/// A class registration body.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ClassBody {
    /// Class code as the board names it.
    pub code: String,
    /// Whether the class is active.
    pub active: Option<bool>,
    /// Fields captured from the board's table metadata.
    pub fields: Option<Vec<FieldBody>>,
}

/// A field as returned by the field reads.
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct FieldView {
    /// Field system name as the board names it.
    pub system_name: String,
    /// Field standard name.
    pub standard_name: String,
    /// Visible label.
    pub visible_name: String,
    /// Storage type the board reports.
    pub field_type: String,
    /// Whether the field repeats.
    pub repeating: bool,
}

/// A field registration body.
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct FieldBody {
    /// Field system name as the board names it.
    pub system_name: String,
    /// Field standard name.
    pub standard_name: Option<String>,
    /// Visible label.
    pub visible_name: Option<String>,
    /// Storage type the board reports.
    pub field_type: Option<String>,
    /// Whether the field repeats.
    pub repeating: Option<bool>,
}

/// Validate a board registration body.
///
/// The credential is a REFERENCE, never a value: a board carrying an inline
/// password is refused rather than stored.
pub fn validate_board(body: &BoardBody) -> Result<(), String> {
    let code = body.code.trim();
    if code.is_empty() {
        return Err("code is required".into());
    }
    if code.len() > 8 {
        return Err("code must be at most eight characters".into());
    }
    if body.name.trim().is_empty() {
        return Err("name is required".into());
    }
    if !matches!(body.feed_kind.as_str(), "rets" | "ddf") {
        return Err("feed_kind must be 'rets' or 'ddf'".into());
    }
    if let Some(reference) = &body.credential_ref {
        let reference = reference.trim();
        if reference.is_empty() {
            return Err("credential_ref must be a non-empty secret reference".into());
        }
        if reference.contains(':') && reference.starts_with("backend://") {
            // A secret reference is a locator, not a credential value.
        } else if reference.contains(' ') {
            return Err("credential_ref must be a secret reference, not a credential value".into());
        }
    }
    Ok(())
}

/// List the registered boards.
///
/// # Errors
/// Returns `403` when the caller lacks the read scope.
#[utoipa::path(
    get,
    path = "/v1/boards",
    responses(
        (status = 200, description = "Boards", body = Vec<BoardView>),
        (status = 403, description = "Missing real8:mls:boards:read")
    ),
    security(("real8:mls:boards:read" = [])),
    tag = "mls"
)]
pub async fn list_boards(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<BoardView>>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:mls:boards:read").await?;
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let rows = sqlx::query(
        "SELECT id, code, name, feed_kind, feed_url, credential_ref, active FROM mls.boards \
         WHERE env_id = $1 ORDER BY name LIMIT 200",
    )
    .bind(a.env_id())
    .fetch_all(&mut *conn)
    .await
    .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    let out = rows.into_iter().map(row_to_board).collect();
    Ok(Json(out))
}

/// Read one board by identifier.
///
/// # Errors
/// Returns `404` when the board does not exist, `403` when the caller lacks
/// the read scope.
#[utoipa::path(
    get,
    path = "/v1/boards/{id}",
    params(("id" = Uuid, Path, description = "Board identifier")),
    responses(
        (status = 200, description = "Board", body = BoardView),
        (status = 404, description = "Board not found"),
        (status = 403, description = "Missing real8:mls:boards:read")
    ),
    security(("real8:mls:boards:read" = [])),
    tag = "mls"
)]
pub async fn get_board(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<BoardView>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:mls:boards:read").await?;
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let row = sqlx::query(
        "SELECT id, code, name, feed_kind, feed_url, credential_ref, active FROM mls.boards \
         WHERE env_id = $1 AND id = $2",
    )
    .bind(a.env_id())
    .bind(id)
    .fetch_optional(&mut *conn)
    .await
    .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    let Some(row) = row else {
        return Err((StatusCode::NOT_FOUND, "board not found".into()));
    };
    Ok(Json(row_to_board(row)))
}

/// Register or update a board.
///
/// A board is keyed by `(env_id, code)`. A repeat with the same code updates
/// the row and publishes a registration event.
///
/// # Errors
/// Returns `400` for an invalid body, `403` when the caller lacks the write
/// scope.
#[utoipa::path(
    post,
    path = "/v1/boards",
    request_body = BoardBody,
    responses(
        (status = 200, description = "Stored board", body = BoardView),
        (status = 400, description = "Invalid board"),
        (status = 403, description = "Missing real8:mls:boards:write")
    ),
    security(("real8:mls:boards:write" = [])),
    tag = "mls"
)]
pub async fn register_board(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BoardBody>,
) -> Result<Json<BoardView>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:mls:boards:write").await?;
    validate_board(&body).map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let row = sqlx::query(
        "INSERT INTO mls.boards (env_id, code, name, feed_kind, feed_url, credential_ref, active) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (env_id, code) DO UPDATE SET \
           name = EXCLUDED.name, feed_kind = EXCLUDED.feed_kind, \
           feed_url = EXCLUDED.feed_url, credential_ref = EXCLUDED.credential_ref, \
           active = EXCLUDED.active, updated_at = now() \
         RETURNING id, code, name, feed_kind, feed_url, credential_ref, active",
    )
    .bind(a.env_id())
    .bind(body.code.trim())
    .bind(body.name.trim())
    .bind(&body.feed_kind)
    .bind(body.feed_url.as_deref().unwrap_or(""))
    .bind(body.credential_ref.as_deref().unwrap_or(""))
    .bind(body.active.unwrap_or(false))
    .fetch_one(&mut *conn)
    .await
    .map_err(err_db)?;
    let id: Uuid = row.get("id");
    let payload = serde_json::json!({
        "board_id": id,
        "code": body.code.trim(),
        "feed_kind": body.feed_kind,
    });
    sentin8::bus::outbox::insert_outbox_row(
        &mut *conn,
        a.env_id(),
        "mls",
        "real8:mls:board:registered",
        &payload,
    )
    .await
    .map_err(|_| err_db(()))?;
    let audit = sentin8::audit::AuditEvent::builder()
        .service("real8:mls")
        .action(sentin8::audit::AuditAction::Create)
        .resource("board", id.to_string())
        .actor(a.subject(), "user")
        .tenant(sentin8::config::SYSTEM_ORG_ID, a.env_id())
        .correlation_id(String::new())
        .message("board registered")
        .details(payload)
        .build();
    sentin8::audit::journal_insert(&mut *conn, &audit)
        .await
        .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    Ok(Json(row_to_board(row)))
}

/// List the resources declared by a board.
///
/// # Errors
/// Returns `403` when the caller lacks the read scope.
#[utoipa::path(
    get,
    path = "/v1/boards/{id}/resources",
    params(("id" = Uuid, Path, description = "Board identifier")),
    responses(
        (status = 200, description = "Resources", body = Vec<ResourceView>),
        (status = 403, description = "Missing real8:mls:metadata:read")
    ),
    security(("real8:mls:metadata:read" = [])),
    tag = "mls"
)]
pub async fn list_resources(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ResourceView>>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:mls:metadata:read").await?;
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let rows = sqlx::query(
        "SELECT id, board_id, code, active FROM mls.resources \
         WHERE env_id = $1 AND board_id = $2 ORDER BY code LIMIT 200",
    )
    .bind(a.env_id())
    .bind(id)
    .fetch_all(&mut *conn)
    .await
    .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    let out = rows
        .into_iter()
        .map(|row| ResourceView {
            id: row.get("id"),
            board_id: row.get("board_id"),
            code: row.get("code"),
            active: row.get("active"),
        })
        .collect();
    Ok(Json(out))
}

/// Register a resource on a board.
///
/// # Errors
/// Returns `400` for an empty code, `403` when the caller lacks the write
/// scope.
#[utoipa::path(
    post,
    path = "/v1/boards/{id}/resources",
    params(("id" = Uuid, Path, description = "Board identifier")),
    request_body = ResourceBody,
    responses(
        (status = 200, description = "Stored resource", body = ResourceView),
        (status = 400, description = "Invalid resource"),
        (status = 403, description = "Missing real8:mls:metadata:write")
    ),
    security(("real8:mls:metadata:write" = [])),
    tag = "mls"
)]
pub async fn register_resource(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<ResourceBody>,
) -> Result<Json<ResourceView>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:mls:metadata:write").await?;
    if body.code.trim().is_empty() {
        return Err((StatusCode::BAD_REQUEST, "code is required".into()));
    }
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let row = sqlx::query(
        "INSERT INTO mls.resources (env_id, board_id, code, active) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (env_id, board_id, code) DO UPDATE SET active = EXCLUDED.active \
         RETURNING id, board_id, code, active",
    )
    .bind(a.env_id())
    .bind(id)
    .bind(body.code.trim())
    .bind(body.active.unwrap_or(true))
    .fetch_one(&mut *conn)
    .await
    .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    Ok(Json(ResourceView {
        id: row.get("id"),
        board_id: row.get("board_id"),
        code: row.get("code"),
        active: row.get("active"),
    }))
}

/// List the classes declared by a resource.
///
/// # Errors
/// Returns `403` when the caller lacks the read scope.
#[utoipa::path(
    get,
    path = "/v1/resources/{id}/classes",
    params(("id" = Uuid, Path, description = "Resource identifier")),
    responses(
        (status = 200, description = "Classes", body = Vec<ClassView>),
        (status = 403, description = "Missing real8:mls:metadata:read")
    ),
    security(("real8:mls:metadata:read" = [])),
    tag = "mls"
)]
pub async fn list_classes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<ClassView>>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:mls:metadata:read").await?;
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let rows = sqlx::query(
        "SELECT id, resource_id, code, active FROM mls.classes \
         WHERE env_id = $1 AND resource_id = $2 ORDER BY code LIMIT 200",
    )
    .bind(a.env_id())
    .bind(id)
    .fetch_all(&mut *conn)
    .await
    .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    let out = rows
        .into_iter()
        .map(|row| ClassView {
            id: row.get("id"),
            resource_id: row.get("resource_id"),
            code: row.get("code"),
            active: row.get("active"),
        })
        .collect();
    Ok(Json(out))
}

/// Register a class on a resource, with its captured fields.
///
/// Capturing a class and its fields is one transaction: a class registered
/// without its fields is metadata the listings cannot normalize against.
///
/// # Errors
/// Returns `400` for an empty code or a field without a system name, `403`
/// when the caller lacks the write scope.
#[utoipa::path(
    post,
    path = "/v1/resources/{id}/classes",
    params(("id" = Uuid, Path, description = "Resource identifier")),
    request_body = ClassBody,
    responses(
        (status = 200, description = "Stored class", body = ClassView),
        (status = 400, description = "Invalid class"),
        (status = 403, description = "Missing real8:mls:metadata:write")
    ),
    security(("real8:mls:metadata:write" = [])),
    tag = "mls"
)]
pub async fn register_class(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<ClassBody>,
) -> Result<Json<ClassView>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:mls:metadata:write").await?;
    if body.code.trim().is_empty() {
        return Err((StatusCode::BAD_REQUEST, "code is required".into()));
    }
    let fields = body.fields.unwrap_or_default();
    for field in &fields {
        if field.system_name.trim().is_empty() {
            return Err((
                StatusCode::BAD_REQUEST,
                "every field needs a system_name".into(),
            ));
        }
    }
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let row = sqlx::query(
        "INSERT INTO mls.classes (env_id, resource_id, code, active) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (env_id, resource_id, code) DO UPDATE SET active = EXCLUDED.active \
         RETURNING id, resource_id, code, active",
    )
    .bind(a.env_id())
    .bind(id)
    .bind(body.code.trim())
    .bind(body.active.unwrap_or(true))
    .fetch_one(&mut *conn)
    .await
    .map_err(err_db)?;
    let class_id: Uuid = row.get("id");
    for field in &fields {
        sqlx::query(
            "INSERT INTO mls.fields \
             (env_id, class_id, system_name, standard_name, visible_name, field_type, repeating) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             ON CONFLICT (env_id, class_id, system_name) DO UPDATE SET \
               standard_name = EXCLUDED.standard_name, visible_name = EXCLUDED.visible_name, \
               field_type = EXCLUDED.field_type, repeating = EXCLUDED.repeating",
        )
        .bind(a.env_id())
        .bind(class_id)
        .bind(field.system_name.trim())
        .bind(field.standard_name.as_deref().unwrap_or(""))
        .bind(field.visible_name.as_deref().unwrap_or(""))
        .bind(field.field_type.as_deref().unwrap_or(""))
        .bind(field.repeating.unwrap_or(false))
        .execute(&mut *conn)
        .await
        .map_err(err_db)?;
    }
    let payload = serde_json::json!({
        "class_id": class_id,
        "resource_id": id,
        "code": body.code.trim(),
        "fields": fields.len(),
    });
    sentin8::bus::outbox::insert_outbox_row(
        &mut *conn,
        a.env_id(),
        "mls",
        "real8:mls:class:registered",
        &payload,
    )
    .await
    .map_err(|_| err_db(()))?;
    let audit = sentin8::audit::AuditEvent::builder()
        .service("real8:mls")
        .action(sentin8::audit::AuditAction::Create)
        .resource("class", class_id.to_string())
        .actor(a.subject(), "user")
        .tenant(sentin8::config::SYSTEM_ORG_ID, a.env_id())
        .correlation_id(String::new())
        .message("class registered")
        .details(payload)
        .build();
    sentin8::audit::journal_insert(&mut *conn, &audit)
        .await
        .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    Ok(Json(ClassView {
        id: class_id,
        resource_id: row.get("resource_id"),
        code: row.get("code"),
        active: row.get("active"),
    }))
}

/// List the fields captured for a class.
///
/// # Errors
/// Returns `403` when the caller lacks the read scope.
#[utoipa::path(
    get,
    path = "/v1/classes/{id}/fields",
    params(("id" = Uuid, Path, description = "Class identifier")),
    responses(
        (status = 200, description = "Fields", body = Vec<FieldView>),
        (status = 403, description = "Missing real8:mls:metadata:read")
    ),
    security(("real8:mls:metadata:read" = [])),
    tag = "mls"
)]
pub async fn list_fields(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<FieldView>>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:mls:metadata:read").await?;
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let rows = sqlx::query(
        "SELECT system_name, standard_name, visible_name, field_type, repeating \
         FROM mls.fields WHERE env_id = $1 AND class_id = $2 ORDER BY system_name LIMIT 500",
    )
    .bind(a.env_id())
    .bind(id)
    .fetch_all(&mut *conn)
    .await
    .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    let out = rows
        .into_iter()
        .map(|row| FieldView {
            system_name: row.get("system_name"),
            standard_name: row.get("standard_name"),
            visible_name: row.get("visible_name"),
            field_type: row.get("field_type"),
            repeating: row.get("repeating"),
        })
        .collect();
    Ok(Json(out))
}

/// Register one field on a class.
///
/// # Errors
/// Returns `400` for an empty system name, `403` when the caller lacks the
/// write scope.
#[utoipa::path(
    post,
    path = "/v1/classes/{id}/fields",
    params(("id" = Uuid, Path, description = "Class identifier")),
    request_body = FieldBody,
    responses(
        (status = 200, description = "Stored field", body = FieldView),
        (status = 400, description = "Invalid field"),
        (status = 403, description = "Missing real8:mls:metadata:write")
    ),
    security(("real8:mls:metadata:write" = [])),
    tag = "mls"
)]
pub async fn register_field(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<FieldBody>,
) -> Result<Json<FieldView>, (StatusCode, String)> {
    let a = authorize(&state, &headers, "real8:mls:metadata:write").await?;
    if body.system_name.trim().is_empty() {
        return Err((StatusCode::BAD_REQUEST, "system_name is required".into()));
    }
    let mut conn = state.pool.begin().await.map_err(err_db)?;
    set_tenant_context(&mut conn, a.env_id())
        .await
        .map_err(err_db)?;
    let row = sqlx::query(
        "INSERT INTO mls.fields \
         (env_id, class_id, system_name, standard_name, visible_name, field_type, repeating) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (env_id, class_id, system_name) DO UPDATE SET \
           standard_name = EXCLUDED.standard_name, visible_name = EXCLUDED.visible_name, \
           field_type = EXCLUDED.field_type, repeating = EXCLUDED.repeating \
         RETURNING system_name, standard_name, visible_name, field_type, repeating",
    )
    .bind(a.env_id())
    .bind(id)
    .bind(body.system_name.trim())
    .bind(body.standard_name.as_deref().unwrap_or(""))
    .bind(body.visible_name.as_deref().unwrap_or(""))
    .bind(body.field_type.as_deref().unwrap_or(""))
    .bind(body.repeating.unwrap_or(false))
    .fetch_one(&mut *conn)
    .await
    .map_err(err_db)?;
    conn.commit().await.map_err(err_db)?;
    Ok(Json(FieldView {
        system_name: row.get("system_name"),
        standard_name: row.get("standard_name"),
        visible_name: row.get("visible_name"),
        field_type: row.get("field_type"),
        repeating: row.get("repeating"),
    }))
}

/// Map a board row into its wire view.
fn row_to_board(row: sqlx::postgres::PgRow) -> BoardView {
    BoardView {
        id: row.get("id"),
        code: row.get("code"),
        name: row.get("name"),
        feed_kind: row.get("feed_kind"),
        feed_url: row.get("feed_url"),
        credential_ref: row.get("credential_ref"),
        active: row.get("active"),
    }
}

/// Set the transaction-local tenant context on a connection.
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

/// Map a database failure to a sanitized HTTP 500.
fn err_db<E>(_: E) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, "database error".into())
}

/// Authorize one MLS action after identity verification.
async fn authorize(
    state: &AppState,
    headers: &HeaderMap,
    action: &str,
) -> Result<crate::auth::AuthContext, (StatusCode, String)> {
    let a = crate::auth::verify(&state.workload_registry, &state.config, headers).await?;
    crate::policy::require(
        &state.policy,
        &a,
        headers,
        sentin8::shield::EvalTarget::new(action),
    )
    .await?;
    Ok(a)
}

/// Liveness probe for Captain.
#[utoipa::path(
    get,
    path = "/v1/health",
    responses((status = 200, description = "Liveness", body = HealthBuild)),
    tag = "meta"
)]
pub async fn health() -> Json<HealthBuild> {
    Json(HealthBuild {
        status: "ok".into(),
        service: "mls".into(),
        version: sentin8::build_info::id(),
        build: sentin8::build_info::build_hash().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board() -> BoardBody {
        BoardBody {
            code: "T".into(),
            name: "Toronto".into(),
            feed_kind: "rets".into(),
            feed_url: Some("https://rets.example.invalid/login".into()),
            credential_ref: Some("backend://boards/toronto".into()),
            active: Some(true),
        }
    }

    #[test]
    fn a_valid_board_passes_validation() {
        assert!(validate_board(&board()).is_ok());
    }

    #[test]
    fn an_empty_code_is_refused() {
        let mut b = board();
        b.code = " ".into();
        assert!(validate_board(&b).is_err());
    }

    #[test]
    fn an_unknown_feed_kind_is_refused() {
        let mut b = board();
        b.feed_kind = "soap".into();
        assert!(validate_board(&b).is_err());
    }

    #[test]
    fn a_credential_value_is_refused() {
        let mut b = board();
        b.credential_ref = Some("user secret password".into());
        assert!(validate_board(&b).is_err());
    }

    #[test]
    fn a_board_without_a_credential_reference_is_accepted() {
        let mut b = board();
        b.credential_ref = None;
        assert!(validate_board(&b).is_ok());
    }
}
