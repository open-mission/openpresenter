//! Permissões da mesa, de voluntários, controles pareados e saídas.
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{ConnectInfo, MatchedPath, Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use op_core::{TeamMember, WsMessage};
use ring::rand::{SecureRandom, SystemRandom};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Sessions {
    generation: u64,
    panel_attempts: Option<(Instant, u8)>,
    master_attempts: Option<(Instant, u8)>,
    tokens: HashMap<String, (Instant, Role)>,
    code: Option<(String, Instant)>,
    attempts: HashMap<IpAddr, (Instant, u8)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    Admin,
    NetworkAdmin,
    Operator(Option<String>),
    Member(String),
    Viewer,
    Output,
}

#[derive(Clone)]
pub struct Access {
    pub role: Role,
    token: Option<String>,
    trusted_device_id: Option<String>,
    peer: IpAddr,
}

impl Role {
    pub fn is_admin(&self) -> bool {
        matches!(self, Self::Admin | Self::NetworkAdmin)
    }
}

impl Access {
    pub fn member(&self) -> Option<&str> {
        match &self.role {
            Role::Member(id) | Role::Operator(Some(id)) => Some(id),
            _ => None,
        }
    }
    pub fn can_control(&self) -> bool {
        matches!(
            self.role,
            Role::Admin | Role::NetworkAdmin | Role::Operator(_)
        )
    }
    pub async fn valid(&self, state: &AppState) -> bool {
        match &self.token {
            None => true,
            Some(token) => state
                .sessions
                .lock()
                .await
                .tokens
                .get(token)
                .is_some_and(|(end, role)| *end > Instant::now() && *role == self.role),
        }
    }
    pub fn accepts(&self, message: &WsMessage) -> bool {
        match message {
            WsMessage::Ping => true,
            WsMessage::Identify { client_type, .. } => match self.role {
                Role::Admin | Role::NetworkAdmin => true,
                Role::Output => matches!(
                    client_type.as_str(),
                    "public" | "stage" | "lower-third" | "obs" | "lower"
                ),
                Role::Member(_) | Role::Operator(_) => client_type == "remote",
                Role::Viewer => false,
            },
            WsMessage::ReloadClients { .. } => self.role.is_admin(),
            _ => self.can_control(),
        }
    }
    pub fn receives(&self, message: &WsMessage) -> bool {
        if self.role.is_admin() {
            return true;
        }
        if matches!(self.role, Role::Viewer | Role::Member(_)) {
            return matches!(message, WsMessage::Pong)
                || (self.member().is_some() && matches!(message, WsMessage::TeamUpdated { .. }));
        }
        match message {
            WsMessage::SyncState { .. }
            | WsMessage::StateUpdated { .. }
            | WsMessage::Pong
            | WsMessage::ReloadClients { .. }
            | WsMessage::MediaItemsUpdated { .. } => true,
            WsMessage::SetlistUpdated { .. } => self.can_control(),
            WsMessage::SettingUpdated { key, .. } => display_key(key),
            WsMessage::TeamUpdated { .. } => self.member().is_some(),
            _ => false,
        }
    }
}

fn display_key(key: &str) -> bool {
    matches!(
        key,
        "public_display"
            | "stage_display"
            | "church_brand"
            | "background_styles_config"
            | "lower_third_display"
            | "song_settings"
    )
}

fn allowed(role: &Role, method: &Method, path: &str, raw: &str) -> bool {
    if role == &Role::NetworkAdmin {
        return !matches!(
            path,
            "/api/auth/panel-pin"
                | "/api/auth/master-password"
                | "/api/auth/trusted-devices"
                | "/api/auth/trusted-devices/{id}"
                | "/api/backup/import"
                | "/api/updater/install"
                | "/api/updater/restart"
        );
    }
    if role == &Role::Admin {
        return true;
    }
    let read = matches!(*method, Method::GET | Method::HEAD);
    if read
        && (matches!(
            path,
            "/ws"
                | "/media/{*subpath}"
                | "/api/media/files/{*subpath}"
                | "/api/media/external-file"
        ) || (path == "/api/settings/{key}"
            && raw.strip_prefix("/api/settings/").is_some_and(display_key)))
    {
        return true;
    }
    if matches!(role, Role::Operator(_) | Role::Member(_))
        && ((read && path == "/api/teams/rosters/active")
            || (*method == Method::PATCH && path == "/api/teams/rosters/{id}/items/{item_id}"))
    {
        return true;
    }
    if !matches!(role, Role::Operator(_)) {
        return false;
    }
    if read {
        return matches!(
            path,
            "/api/setlists"
                | "/api/setlists/{id}"
                | "/api/songs"
                | "/api/songs/{id}"
                | "/api/songs/tags"
                | "/api/timer"
                | "/api/bibles"
                | "/api/bibles/{id}/books"
                | "/api/bibles/{id}/books/{book_id}/chapters"
                | "/api/bibles/{id}/books/{book_id}/chapters/{chapter}/verses"
                | "/api/bibles/{id}/search"
                | "/api/bibles/parse-reference"
        );
    }
    *method == Method::POST
        && matches!(
            path,
            "/api/presentation/live"
                | "/api/presentation/mode"
                | "/api/presentation/stop"
                | "/api/presentation/blackout"
                | "/api/presentation/clear"
                | "/api/presentation/wallpaper"
                | "/api/presentation/quick-media"
                | "/api/presentation/audio-playback"
                | "/api/presentation/audio-playback/clear"
                | "/api/timer/start"
                | "/api/timer/pause"
                | "/api/timer/reset"
                | "/api/timer/message"
                | "/api/timer/overtime"
                | "/api/timer/set"
        )
}

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

pub async fn guard(State(state): State<AppState>, mut req: Request, next: Next) -> Response {
    let path = req
        .extensions()
        .get::<MatchedPath>()
        .map(|m| m.as_str())
        .unwrap_or("");
    if path.is_empty() {
        return next.run(req).await;
    }
    let headers = req.headers();
    let host = text(headers, "host").unwrap_or_default();
    if headers.contains_key("origin")
        && !text(headers, "origin").is_some_and(|origin| {
            origin
                .strip_prefix("http://")
                .or_else(|| origin.strip_prefix("https://"))
                == Some(host)
        })
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if text(headers, "sec-fetch-site") == Some("cross-site")
        && text(headers, "sec-fetch-mode") != Some("navigate")
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip())
        .unwrap_or(IpAddr::from([0, 0, 0, 0]));
    let local_host = host
        .parse::<axum::http::uri::Authority>()
        .is_ok_and(|h| matches!(h.host(), "localhost" | "127.0.0.1" | "[::1]"))
        && ![
            "forwarded",
            "x-forwarded-for",
            "x-real-ip",
            "x-forwarded-host",
            "x-forwarded-proto",
        ]
        .iter()
        .any(|name| headers.contains_key(*name));
    let local = peer.is_loopback() && local_host;
    let admin_origin = local
        || (local_host
            && std::env::var("OPENPRESENTER_ADMIN_PEER")
                .ok()
                .and_then(|ip| ip.parse::<IpAddr>().ok())
                == Some(peer));
    if path == "/api/auth/local" && !admin_origin {
        return StatusCode::FORBIDDEN.into_response();
    }
    let cookie = text(headers, "cookie").and_then(|value| {
        value
            .split(';')
            .find_map(|s| s.trim().strip_prefix("op_session="))
    });
    let trusted_cookie = text(headers, "cookie")
        .and_then(|value| {
            value
                .split(';')
                .find_map(|s| s.trim().strip_prefix("op_trusted_device="))
        })
        .map(str::to_owned);
    let mut access = Access {
        role: if local { Role::Admin } else { Role::Viewer },
        token: None,
        trusted_device_id: None,
        peer,
    };
    if !local
        && let Some(key) = cookie
        && let Some((end, role)) = state.sessions.lock().await.tokens.get(key)
        && *end > Instant::now()
        && (*role != Role::Admin || admin_origin)
    {
        access.role = role.clone();
        access.token = Some(key.to_owned());
    }
    if !local
        && access.role == Role::Viewer
        && let Some(dev_token) = trusted_cookie
        && let Some(db) = state.db.as_ref()
        && let Ok(Some(record)) = db.lock().await.check_trusted_device_token(&dev_token)
    {
        access.role = Role::Operator(None);
        access.trusted_device_id = Some(record.id);
    }
    if path == "/ws" && req.uri().query().is_some_and(|q| q == "output=1") {
        access.role = Role::Output;
        access.token = None;
    }
    if path == "/api/status" && !access.role.is_admin() && req.method() == Method::GET {
        return Json(json!({"app_name":op_core::APP_NAME,"version":op_core::VERSION}))
            .into_response();
    }
    if path == "/api/songs/{id}" && req.method() == Method::GET && !access.can_control() {
        let active = state.presentation.read().await.active_media_id.clone();
        if active
            .as_deref()
            .is_none_or(|id| Some(id) != req.uri().path().strip_prefix("/api/songs/"))
        {
            return StatusCode::FORBIDDEN.into_response();
        }
    } else if !matches!(
        path,
        "/api/auth/session"
            | "/api/auth/member"
            | "/api/auth/members"
            | "/api/auth/departments"
            | "/api/auth/pair"
            | "/api/auth/master"
            | "/api/auth/trusted-device/activate"
            | "/api/auth/panel"
            | "/api/auth/logout"
            | "/api/auth/local"
    ) && !allowed(&access.role, req.method(), path, req.uri().path())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let secure_origin = text(headers, "origin").is_some_and(|value| value.starts_with("https://"));
    let private = path.starts_with("/api/auth/");
    let revoke = (path == "/api/teams/members/{id}"
        && matches!(*req.method(), Method::PUT | Method::DELETE))
        || path == "/api/backup/import";
    let restoring = path == "/api/backup/import";
    req.extensions_mut().insert(access);
    let mut response = next.run(req).await;
    if revoke && response.status().is_success() {
        let mut sessions = state.sessions.lock().await;
        sessions.revoke();
        if restoring {
            sessions
                .tokens
                .retain(|_, (_, role)| *role != Role::NetworkAdmin);
        }
    }
    response
        .headers_mut()
        .remove(header::ACCESS_CONTROL_ALLOW_ORIGIN);
    if private {
        if secure_origin {
            let secured: Vec<_> = response
                .headers()
                .get_all(header::SET_COOKIE)
                .iter()
                .filter_map(|v| v.to_str().ok())
                .filter_map(|s| format!("{s}; Secure").parse().ok())
                .collect();
            if !secured.is_empty() {
                response.headers_mut().remove(header::SET_COOKIE);
                for value in secured {
                    response.headers_mut().append(header::SET_COOKIE, value);
                }
            }
        }
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static("no-store"),
        );
    }
    response
}

impl Sessions {
    fn revoke(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.tokens.retain(|_, (_, role)| role.is_admin());
        self.code = None;
    }
    fn attempt(&mut self, peer: IpAddr) -> Result<(), StatusCode> {
        let now = Instant::now();
        self.attempts.retain(|_, (end, _)| *end > now);
        if self.attempts.len() >= 1024 {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        let (_, count) = self
            .attempts
            .entry(peer)
            .or_insert((now + Duration::from_secs(60), 0));
        if *count >= 6 {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        *count += 1;
        Ok(())
    }
    fn issue(&mut self, access: &Access, role: Role, value: Value) -> Result<Response, StatusCode> {
        let mut bytes = [0u8; 32];
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let key: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let now = Instant::now();
        self.tokens.retain(|_, (end, _)| *end > now);
        if let Some(old) = &access.token {
            self.tokens.remove(old);
        }
        if self.tokens.len() >= 1024 {
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }
        self.tokens
            .insert(key.clone(), (now + Duration::from_secs(43200), role));
        Ok((
            [(
                header::SET_COOKIE,
                format!("op_session={key}; Path=/; HttpOnly; SameSite=Strict; Max-Age=43200"),
            )],
            Json(value),
        )
            .into_response())
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/auth/session", get(session))
        .route("/api/auth/panel", post(panel_login))
        .route("/api/auth/panel-pin", post(configure_pin))
        .route("/api/auth/master", post(master_login))
        .route("/api/auth/master-password", post(configure_master_password))
        .route(
            "/api/auth/trusted-devices",
            get(list_trusted_devices).post(add_trusted_device),
        )
        .route(
            "/api/auth/trusted-devices/{id}",
            delete(revoke_trusted_device),
        )
        .route(
            "/api/auth/trusted-device/activate",
            post(activate_trusted_device),
        )
        .route("/api/auth/code", post(code))
        .route("/api/auth/pair", post(pair))
        .route("/api/auth/member", post(member))
        .route("/api/auth/members", get(members))
        .route("/api/auth/departments", get(departments))
        .route("/api/auth/logout", post(logout))
        .route("/api/auth/revoke", post(revoke))
        .route("/api/auth/local", post(local))
        .layer(axum::extract::DefaultBodyLimit::max(4096))
        .with_state(state)
}

async fn session(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
) -> Json<Value> {
    let role = match access.role {
        Role::Admin | Role::NetworkAdmin => "admin",
        Role::Operator(_) => "operator",
        Role::Member(_) => "member",
        _ => "anonymous",
    };
    let (enabled, master_enabled) = match &state.db {
        Some(db) => {
            let guard = db.lock().await;
            (
                guard.network_pin_enabled().unwrap_or(false),
                guard.remote_master_password_enabled().unwrap_or(false),
            )
        }
        None => (false, false),
    };
    Json(json!({
        "role": role,
        "member_id": access.member(),
        "local_admin": access.role == Role::Admin,
        "panel_enabled": enabled,
        "master_enabled": master_enabled,
        "trusted_device": access.trusted_device_id.is_some(),
    }))
}

#[derive(Deserialize)]
struct MasterPasswordInput {
    password: String,
}

impl MasterPasswordInput {
    fn valid(&self) -> bool {
        let len = self.password.chars().count();
        (4..=64).contains(&len)
    }
}

async fn configure_master_password(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
    Json(input): Json<MasterPasswordInput>,
) -> Result<StatusCode, StatusCode> {
    if access.role != Role::Admin {
        return Err(StatusCode::FORBIDDEN);
    }
    if !input.password.is_empty() && !input.valid() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let db = state.db.clone().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    tokio::task::spawn_blocking(move || {
        db.blocking_lock()
            .set_remote_master_password(&input.password)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut sessions = state.sessions.lock().await;
    sessions.generation = sessions.generation.wrapping_add(1);
    sessions.master_attempts = None;
    Ok(StatusCode::NO_CONTENT)
}

async fn master_login(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
    Json(input): Json<MasterPasswordInput>,
) -> Result<Response, StatusCode> {
    if !input.valid() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let generation = {
        let mut sessions = state.sessions.lock().await;
        sessions.attempt(access.peer)?;
        let now = Instant::now();
        let window = sessions.master_attempts.get_or_insert((now, 0));
        if now.duration_since(window.0) >= Duration::from_secs(300) {
            *window = (now, 0);
        }
        if window.1 >= 10 {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        window.1 += 1;
        sessions.generation
    };
    let db = state.db.clone().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let verify = db
        .lock()
        .await
        .remote_master_password_check()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let valid = tokio::task::spawn_blocking(move || verify(&input.password))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut sessions = state.sessions.lock().await;
    if !valid || generation != sessions.generation {
        return Err(StatusCode::UNAUTHORIZED);
    }
    sessions.master_attempts = None;
    sessions.issue(
        &access,
        Role::Operator(access.member().map(str::to_owned)),
        json!({"ok": true}),
    )
}

fn device_json(d: op_db::TrustedDeviceRecord) -> Value {
    json!({
        "id": d.id,
        "name": d.name,
        "created_at": d.created_at,
        "last_used_at": d.last_used_at,
    })
}

async fn list_trusted_devices(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
) -> Result<Json<Vec<Value>>, StatusCode> {
    if access.role != Role::Admin {
        return Err(StatusCode::FORBIDDEN);
    }
    let db = state.db.as_ref().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let list = db
        .lock()
        .await
        .list_trusted_devices()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(list.into_iter().map(device_json).collect()))
}

#[derive(Deserialize)]
struct NewTrustedDevice {
    name: String,
}

async fn add_trusted_device(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
    Json(input): Json<NewTrustedDevice>,
) -> Result<Json<Value>, StatusCode> {
    if access.role != Role::Admin {
        return Err(StatusCode::FORBIDDEN);
    }
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let db = state.db.as_ref().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let (record, token) = db
        .lock()
        .await
        .add_trusted_device(name)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let pairing_path = format!("/remote?device={token}");
    Ok(Json(json!({
        "device": device_json(record),
        "token": token,
        "pairing_path": pairing_path,
    })))
}

async fn revoke_trusted_device(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<StatusCode, StatusCode> {
    if access.role != Role::Admin {
        return Err(StatusCode::FORBIDDEN);
    }
    let db = state.db.as_ref().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let removed = db
        .lock()
        .await
        .revoke_trusted_device(&id)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if !removed {
        return Err(StatusCode::NOT_FOUND);
    }
    let mut sessions = state.sessions.lock().await;
    sessions.generation = sessions.generation.wrapping_add(1);
    sessions
        .tokens
        .retain(|_, (_, role)| !matches!(role, Role::Operator(_)));
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct ActivateTrustedDevice {
    token: String,
}

async fn activate_trusted_device(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
    Json(input): Json<ActivateTrustedDevice>,
) -> Result<Response, StatusCode> {
    {
        let mut sessions = state.sessions.lock().await;
        sessions.attempt(access.peer)?;
    }
    let token = input.token.trim().to_owned();
    let db = state.db.as_ref().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let record = {
        let guard = db.lock().await;
        let found = guard
            .check_trusted_device_token(&token)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        if let Some(ref rec) = found {
            let _ = guard.touch_trusted_device(&rec.id);
        }
        found
    }
    .ok_or(StatusCode::UNAUTHORIZED)?;

    let mut sessions = state.sessions.lock().await;
    let mut resp = sessions.issue(
        &access,
        Role::Operator(access.member().map(str::to_owned)),
        json!({
            "ok": true,
            "device": device_json(record),
        }),
    )?;
    let persistent_cookie =
        format!("op_trusted_device={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=31536000");
    if let Ok(val) = header::HeaderValue::from_str(&persistent_cookie) {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    Ok(resp)
}

#[derive(Deserialize)]
struct PanelPin {
    pin: String,
}

impl PanelPin {
    fn valid(&self) -> bool {
        (3..=12).contains(&self.pin.len()) && self.pin.bytes().all(|b| b.is_ascii_digit())
    }
}

async fn configure_pin(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
    Json(input): Json<PanelPin>,
) -> Result<StatusCode, StatusCode> {
    if access.role != Role::Admin {
        return Err(StatusCode::FORBIDDEN);
    }
    if !input.pin.is_empty() && !input.valid() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let db = state.db.clone().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    tokio::task::spawn_blocking(move || db.blocking_lock().set_network_pin(&input.pin))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut sessions = state.sessions.lock().await;
    sessions.generation = sessions.generation.wrapping_add(1);
    sessions
        .tokens
        .retain(|_, (_, role)| *role != Role::NetworkAdmin);
    sessions.panel_attempts = None;
    Ok(StatusCode::NO_CONTENT)
}

async fn panel_login(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
    Json(input): Json<PanelPin>,
) -> Result<Response, StatusCode> {
    if !input.valid() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let generation = {
        let mut sessions = state.sessions.lock().await;
        sessions.attempt(access.peer)?;
        let now = Instant::now();
        let window = sessions.panel_attempts.get_or_insert((now, 0));
        if now.duration_since(window.0) >= Duration::from_secs(300) {
            *window = (now, 0)
        }
        if window.1 >= 10 {
            return Err(StatusCode::TOO_MANY_REQUESTS);
        }
        window.1 += 1;
        sessions.generation
    };
    let db = state.db.clone().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let verify = db
        .lock()
        .await
        .network_pin_check()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let valid = tokio::task::spawn_blocking(move || verify(&input.pin))
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut sessions = state.sessions.lock().await;
    if !valid || generation != sessions.generation {
        return Err(StatusCode::UNAUTHORIZED);
    }
    sessions.panel_attempts = None;
    sessions.issue(&access, Role::NetworkAdmin, json!({"ok":true}))
}

async fn code(State(state): State<AppState>) -> Result<Json<Value>, StatusCode> {
    let mut bytes = [0u8; 4];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let code = format!("{:06}", u32::from_le_bytes(bytes) % 1_000_000);
    state.sessions.lock().await.code =
        Some((code.clone(), Instant::now() + Duration::from_secs(300)));
    Ok(Json(json!({"code":code})))
}
#[derive(Deserialize)]
struct Pair {
    code: String,
}
async fn pair(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
    Json(input): Json<Pair>,
) -> Result<Response, StatusCode> {
    let mut sessions = state.sessions.lock().await;
    sessions.attempt(access.peer)?;
    if !sessions
        .code
        .as_ref()
        .is_some_and(|(code, end)| *end > Instant::now() && code == &input.code)
    {
        return Err(StatusCode::UNAUTHORIZED);
    }
    sessions.code = None;
    sessions.issue(
        &access,
        Role::Operator(access.member().map(str::to_owned)),
        json!({"ok":true}),
    )
}
#[derive(Deserialize)]
struct Local {
    key: String,
}
async fn local(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
    Json(input): Json<Local>,
) -> Result<Response, StatusCode> {
    let mut sessions = state.sessions.lock().await;
    sessions.attempt(access.peer)?;
    if !std::env::var("OPENPRESENTER_ADMIN_KEY")
        .is_ok_and(|key| key.len() >= 32 && key == input.key)
    {
        return Err(StatusCode::UNAUTHORIZED);
    }
    sessions.issue(&access, Role::Admin, json!({"ok":true}))
}
async fn logout(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
) -> impl IntoResponse {
    if let Some(key) = access.token {
        state.sessions.lock().await.tokens.remove(&key);
    }
    (
        StatusCode::NO_CONTENT,
        [(
            header::SET_COOKIE,
            "op_session=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0",
        )],
    )
}
async fn revoke(State(state): State<AppState>, Extension(access): Extension<Access>) -> StatusCode {
    let mut sessions = state.sessions.lock().await;
    sessions.revoke();
    sessions
        .tokens
        .retain(|token, _| Some(token) == access.token.as_ref());
    StatusCode::NO_CONTENT
}
fn profile(m: TeamMember) -> Value {
    json!({"id":m.id,"name":m.name,"role":m.role,"color":m.color,"department_ids":m.department_ids,"has_pin":m.has_pin,"is_active":m.is_active,"can_control_remote":false})
}
async fn members(State(state): State<AppState>) -> Result<Json<Vec<Value>>, StatusCode> {
    let db = state
        .db
        .as_ref()
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?
        .lock()
        .await;
    Ok(Json(
        db.list_team_members(false)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .into_iter()
            .filter(|m| m.is_active)
            .map(profile)
            .collect(),
    ))
}
async fn departments(State(state): State<AppState>) -> Result<Json<Vec<Value>>, StatusCode> {
    let db = state
        .db
        .as_ref()
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?
        .lock()
        .await;
    Ok(Json(
        db.list_team_departments()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .into_iter()
            .map(|d| json!({"id":d.id,"name":d.name,"color":d.color,"icon":d.icon}))
            .collect(),
    ))
}
#[derive(Deserialize)]
struct Login {
    id: String,
    pin: String,
}
async fn member(
    State(state): State<AppState>,
    Extension(access): Extension<Access>,
    Json(login): Json<Login>,
) -> Result<Response, StatusCode> {
    let generation = {
        let mut sessions = state.sessions.lock().await;
        sessions.attempt(access.peer)?;
        sessions.generation
    };
    let db = state.db.clone().ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let user = tokio::task::spawn_blocking(move || {
        let db = db.blocking_lock();
        let member = db.get_team_member(&login.id).ok()??;
        (member.is_active && db.verify_member_pin(&login.id, &login.pin).ok()?).then_some(member)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::UNAUTHORIZED)?;
    // Uma revogação durante a verificação do PIN também invalida este login.
    let mut sessions = state.sessions.lock().await;
    if sessions.generation != generation {
        return Err(StatusCode::UNAUTHORIZED);
    }
    sessions.issue(&access, Role::Member(user.id.clone()), profile(user))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use tower::ServiceExt;

    fn request(method: &str, path: &str, host: &str, body: Value) -> Request {
        let mut req = Request::builder()
            .method(method)
            .uri(path)
            .header("host", host)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        req.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 3000))));
        req
    }
    #[tokio::test]
    async fn network_panel_requires_local_setup_and_revokes_old_sessions() {
        let (state, _dir) = crate::tests::mock_state_with_db();
        let app = crate::build_router(state.clone());
        let local = |pin: &str| {
            request(
                "POST",
                "/api/auth/panel-pin",
                "localhost",
                json!({"pin":pin}),
            )
        };
        let remote =
            |pin: &str| request("POST", "/api/auth/panel", "mesa.test", json!({"pin":pin}));
        assert_eq!(
            app.clone().oneshot(remote("234")).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            app.clone().oneshot(local("12a")).await.unwrap().status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            app.clone().oneshot(local("234")).await.unwrap().status(),
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            app.clone().oneshot(remote("123")).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let login = app.clone().oneshot(remote("234")).await.unwrap();
        assert_eq!(login.status(), StatusCode::OK);
        let cookie = login.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap();
        let authenticated = |method, path| {
            let mut req = request(method, path, "mesa.test", json!({"pin":"1234"}));
            req.headers_mut()
                .insert(header::COOKIE, cookie.parse().unwrap());
            req
        };
        let admin = || authenticated("GET", "/api/connections");
        assert_eq!(
            app.clone().oneshot(admin()).await.unwrap().status(),
            StatusCode::OK
        );
        assert_eq!(
            app.clone()
                .oneshot(authenticated("POST", "/api/auth/panel-pin"))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        let socket = Access {
            role: Role::NetworkAdmin,
            token: Some(cookie.split_once('=').unwrap().1.into()),
            trusted_device_id: None,
            peer: IpAddr::from([127, 0, 0, 1]),
        };
        assert!(socket.valid(&state).await && socket.accepts(&WsMessage::StopPresentation));
        assert_eq!(
            app.clone().oneshot(local("987654")).await.unwrap().status(),
            StatusCode::NO_CONTENT
        );
        assert!(!socket.valid(&state).await);
        assert_eq!(
            app.clone().oneshot(admin()).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            app.clone().oneshot(local("")).await.unwrap().status(),
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            app.oneshot(remote("987654")).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn operator_code_is_local_single_use_and_revocable() {
        let state = crate::tests::mock_state();
        let app = crate::build_router(state.clone());
        let admin = || request("POST", "/api/auth/code", "localhost", Value::Null);
        let mut cross = admin();
        cross
            .headers_mut()
            .insert("origin", "https://elsewhere.invalid".parse().unwrap());
        assert_eq!(
            app.clone().oneshot(cross).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        let mut proxy = admin();
        proxy
            .headers_mut()
            .insert("x-forwarded-for", "127.0.0.1".parse().unwrap());
        assert_eq!(
            app.clone().oneshot(proxy).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        let mut lan = admin();
        lan.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([192, 168, 1, 4], 3000))));
        assert_eq!(
            app.clone().oneshot(lan).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        let mut remote_login = request(
            "POST",
            "/api/auth/local",
            "localhost",
            json!({"key":"unused"}),
        );
        remote_login
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([192, 0, 2, 55], 3000))));
        assert_eq!(
            app.clone().oneshot(remote_login).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
        let code = app.clone().oneshot(admin()).await.unwrap();
        let value: Value =
            serde_json::from_slice(&to_bytes(code.into_body(), 1024).await.unwrap()).unwrap();
        let pair = || request("POST", "/api/auth/pair", "mesa.test", value.clone());
        let accepted = app.clone().oneshot(pair()).await.unwrap();
        let cookie = accepted.headers()[header::SET_COOKIE].to_str().unwrap();
        assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
        assert_eq!(
            app.clone().oneshot(pair()).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
        let authorized = |path: &str| {
            let mut req = request("POST", path, "mesa.test", Value::Null);
            req.headers_mut()
                .insert("cookie", cookie.split(';').next().unwrap().parse().unwrap());
            req
        };
        let command = "/api/presentation/stop";
        assert_eq!(
            app.clone()
                .oneshot(authorized(command))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            app.clone()
                .oneshot(authorized("/api/auth/code"))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            app.clone()
                .oneshot(request(
                    "POST",
                    "/api/auth/revoke",
                    "localhost",
                    Value::Null
                ))
                .await
                .unwrap()
                .status(),
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            app.oneshot(authorized(command)).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
    }

    #[tokio::test]
    async fn expired_or_revoked_socket_cannot_control() {
        let state = crate::tests::mock_state();
        let mut access = Access {
            peer: IpAddr::from([192, 168, 1, 2]),
            role: Role::Viewer,
            token: None,
            trusted_device_id: None,
        };
        assert!(!access.accepts(&WsMessage::StopPresentation));
        assert!(!access.receives(&WsMessage::ConnectionsUpdated {
            connections: vec![]
        }));
        assert!(!access.receives(&WsMessage::SettingUpdated {
            key: "private".into(),
            value: None
        }));
        assert!(access.receives(&WsMessage::Pong));
        let media = WsMessage::MediaItemsUpdated {
            media_items: vec![],
        };
        let identify: WsMessage =
            serde_json::from_value(json!({"type":"identify","payload":{"client_type":"stage"}}))
                .unwrap();
        for role in [Role::Viewer, Role::Member("member".into())] {
            access.role = role;
            assert!(!access.receives(&media));
            assert!(!access.accepts(&identify));
        }
        access.role = Role::Output;
        assert!(access.receives(&media));
        assert!(access.accepts(&identify));
        assert!(!access.accepts(&WsMessage::StopPresentation));
        access.role = Role::Operator(None);
        access.token = Some("test".into());
        let mut sessions = state.sessions.lock().await;
        sessions
            .tokens
            .insert("test".into(), (Instant::now(), access.role.clone()));
        drop(sessions);
        assert!(!access.valid(&state).await);
        let mut sessions = state.sessions.lock().await;
        sessions.tokens.insert(
            "test".into(),
            (
                Instant::now() + Duration::from_secs(60),
                access.role.clone(),
            ),
        );
        drop(sessions);
        assert!(access.valid(&state).await);
        state.sessions.lock().await.revoke();
        assert!(!access.valid(&state).await);
    }
    #[test]
    fn login_attempts_are_limited_per_address() {
        let mut sessions = Sessions::default();
        let peer = IpAddr::from([192, 168, 1, 2]);
        for _ in 0..6 {
            sessions.attempt(peer).unwrap();
        }
        assert_eq!(sessions.attempt(peer), Err(StatusCode::TOO_MANY_REQUESTS));
        assert!(sessions.attempt(IpAddr::from([192, 168, 1, 3])).is_ok());
    }
}
