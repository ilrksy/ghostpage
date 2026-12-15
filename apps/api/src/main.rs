mod google;

use anyhow::{ensure, Context, Result};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{DefaultBodyLimit, FromRequest, FromRequestParts, Path, Request, State},
    http::{header, request::Parts, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::Utc;
use ghost_application::Gemini;
use ghost_domain::{duration_minutes, required, Page};
use ghost_infrastructure::{Account, Db, Error as DbError, OwnedPage};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    env,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;
use tower_http::{
    services::{ServeDir, ServeFile},
    timeout::TimeoutLayer,
};
use url::Url;
use uuid::Uuid;

#[derive(Clone)]
struct App {
    db: Db,
    origin: String,
    secure: bool,
    moderator: Option<[u8; 32]>,
    gemini: Option<Gemini>,
    google: Option<google::GoogleAuth>,
    dummy_hash: Arc<String>,
    password_slots: Arc<Semaphore>,
    ai_slots: Arc<Semaphore>,
    auth_limit: Arc<Limiter>,
    report_limit: Arc<Limiter>,
}

struct Limiter {
    window: Duration,
    max: usize,
    hits: Mutex<VecDeque<Instant>>,
}
impl Limiter {
    fn new(seconds: u64, max: usize) -> Arc<Self> {
        Arc::new(Self {
            window: Duration::from_secs(seconds),
            max,
            hits: Mutex::default(),
        })
    }
    fn take(&self) -> ApiResult<()> {
        let mut hits = self.hits.lock().map_err(|_| ApiError::internal())?;
        let now = Instant::now();
        while hits
            .front()
            .is_some_and(|event| now.duration_since(*event) >= self.window)
        {
            hits.pop_front();
        }
        if hits.len() >= self.max {
            return Err(ApiError::busy());
        }
        hits.push_back(now);
        Ok(())
    }
}

#[derive(Debug)]
struct ApiError(StatusCode, &'static str, &'static str);
type ApiResult<T> = std::result::Result<T, ApiError>;
impl ApiError {
    fn invalid(message: &'static str) -> Self {
        Self(StatusCode::BAD_REQUEST, "invalid_input", message)
    }
    fn unauthenticated() -> Self {
        Self(
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
            "Sign in to continue.",
        )
    }
    fn busy() -> Self {
        Self(
            StatusCode::TOO_MANY_REQUESTS,
            "busy",
            "Too many requests. Try again shortly.",
        )
    }
    fn internal() -> Self {
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Something went wrong. Try again shortly.",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let request_id = Uuid::new_v4();
        if self.0.is_server_error() {
            tracing::warn!(%request_id, code=self.1, status=self.0.as_u16(), "Request failed");
        }
        (
            self.0,
            Json(json!({"code":self.1,"message":self.2,"request_id":request_id})),
        )
            .into_response()
    }
}

impl From<DbError> for ApiError {
    fn from(error: DbError) -> Self {
        match error {
            DbError::Missing => Self(
                StatusCode::NOT_FOUND,
                "not_found",
                "This resource does not exist.",
            ),
            DbError::Conflict => Self(
                StatusCode::CONFLICT,
                "stale_draft",
                "This draft changed on another device. Reload the saved version.",
            ),
            DbError::Revoked => Self(
                StatusCode::CONFLICT,
                "page_revoked",
                "This page has been revoked.",
            ),
            DbError::Limit => Self(
                StatusCode::TOO_MANY_REQUESTS,
                "limit_reached",
                "You reached the limit for this action.",
            ),
            DbError::Email => Self(
                StatusCode::CONFLICT,
                "account_exists",
                "An account already uses this email.",
            ),
            DbError::GoogleAlreadyLinked => Self(
                StatusCode::CONFLICT,
                "google_already_linked",
                "This Google account cannot be linked to the current workspace.",
            ),
            DbError::GoogleLinkSessionEnded => Self::unauthenticated(),
            DbError::Sql(_) => Self::internal(),
        }
    }
}

struct Input<T>(T);
impl<T: DeserializeOwned> FromRequest<App> for Input<T> {
    type Rejection = ApiError;
    async fn from_request(req: Request, app: &App) -> ApiResult<Self> {
        match Json::<T>::from_request(req, app).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(error) if error.status() == StatusCode::PAYLOAD_TOO_LARGE => Err(ApiError(
                StatusCode::PAYLOAD_TOO_LARGE,
                "body_too_large",
                "The request body is too large.",
            )),
            Err(_) => Err(ApiError::invalid(
                "Send valid JSON with the expected fields.",
            )),
        }
    }
}

fn hash(secret: &str) -> [u8; 32] {
    Sha256::digest(secret.as_bytes()).into()
}

fn cookie(app: &App, key: &str, seconds: u64) -> HeaderValue {
    signed_cookie(app, session_cookie_name(app), key, seconds)
}

fn session_cookie_name(app: &App) -> &'static str {
    if app.secure {
        "__Host-ghostpage"
    } else {
        "ghostpage"
    }
}

fn signed_cookie(app: &App, name: &str, key: &str, seconds: u64) -> HeaderValue {
    let secure = if app.secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{name}={key}; Path=/; HttpOnly; SameSite=Lax; Max-Age={seconds}{secure}"
    ))
    .expect("cookie names and generated tokens are header safe")
}

fn current_session(app: &App, headers: &HeaderMap) -> Option<[u8; 32]> {
    read_cookie(headers, session_cookie_name(app))
}

fn read_cookie(headers: &HeaderMap, name: &str) -> Option<[u8; 32]> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|part| part.trim().split_once('='))
        .find(|(key, value)| {
            *key == name && value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .map(|(_, value)| hash(value))
}

struct SignedIn(Account);
impl FromRequestParts<App> for SignedIn {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> ApiResult<Self> {
        let token = current_session(app, &parts.headers).ok_or_else(ApiError::unauthenticated)?;
        app.db
            .session(&token)
            .await?
            .map(Self)
            .ok_or_else(ApiError::unauthenticated)
    }
}

fn new_token() -> ApiResult<String> {
    let bytes = random()?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn random() -> ApiResult<[u8; 32]> {
    let mut bytes = [0_u8; 32];
    getrandom::getrandom(&mut bytes).map_err(|_| ApiError::internal())?;
    Ok(bytes)
}

fn password_hash(password: &str) -> ApiResult<String> {
    let salt = SaltString::encode_b64(&random()?[..16]).map_err(|_| ApiError::internal())?;
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|value| value.to_string())
        .map_err(|_| ApiError::internal())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Credentials {
    email: String,
    password: String,
}

impl Credentials {
    fn normalize(self, register: bool) -> ApiResult<(String, String)> {
        let email = canonical_email(&self.email).ok_or_else(|| {
            ApiError::invalid(
                "Enter a valid email address and a password of at least 12 characters.",
            )
        })?;
        if self.password.len() > 128
            || self.password.is_empty()
            || (register && self.password.chars().count() < 12)
        {
            return Err(ApiError::invalid(
                "Enter a valid email address and a password of at least 12 characters.",
            ));
        }
        Ok((email, self.password))
    }
}

fn canonical_email(value: &str) -> Option<String> {
    let email = value.trim().to_ascii_lowercase();
    let valid_email = email.len() <= 254
        && email.is_ascii()
        && !email
            .bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
        && email.split_once('@').is_some_and(|(name, domain)| {
            !name.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        });
    valid_email.then_some(email)
}

async fn register(
    State(app): State<App>,
    headers: HeaderMap,
    Input(input): Input<Credentials>,
) -> ApiResult<Response> {
    app.auth_limit.take()?;
    let (email, password) = input.normalize(true)?;
    let permit = app
        .password_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::busy())?;
    let encoded = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        password_hash(&password)
    })
    .await
    .map_err(|_| ApiError::internal())??;
    let key = new_token()?;
    let account = app.db.register(&email, &encoded, &hash(&key)).await?;
    if let Some(old) = current_session(&app, &headers) {
        app.db.clear_session(&old).await?;
    }
    Ok((
        StatusCode::CREATED,
        [(header::SET_COOKIE, cookie(&app, &key, 604800))],
        Json(account),
    )
        .into_response())
}

async fn login(
    State(app): State<App>,
    headers: HeaderMap,
    Input(input): Input<Credentials>,
) -> ApiResult<Response> {
    app.auth_limit.take()?;
    let (email, password) = input.normalize(false)?;
    let permit = app
        .password_slots
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::busy())?;
    let record = app.db.credentials(&email).await?;
    let (id, encoded) = record.map_or_else(
        || (None, (*app.dummy_hash).clone()),
        |(id, value)| (Some(id), value),
    );
    let verified = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        PasswordHash::new(&encoded).is_ok_and(|encoded| {
            Argon2::default()
                .verify_password(password.as_bytes(), &encoded)
                .is_ok()
        })
    })
    .await
    .map_err(|_| ApiError::internal())?;
    let id = id.filter(|_| verified).ok_or(ApiError(
        StatusCode::UNAUTHORIZED,
        "invalid_credentials",
        "The email or password is incorrect.",
    ))?;
    let key = new_token()?;
    let digest = hash(&key);
    app.db
        .rotate_session(id, &digest, current_session(&app, &headers).map(Vec::from))
        .await?;
    let account = app
        .db
        .session(&digest)
        .await?
        .ok_or_else(ApiError::internal)?;
    Ok((
        [(header::SET_COOKIE, cookie(&app, &key, 604800))],
        Json(account),
    )
        .into_response())
}

async fn logout(State(app): State<App>, headers: HeaderMap) -> ApiResult<Response> {
    if let Some(token) = current_session(&app, &headers) {
        app.db.clear_session(&token).await?;
    }
    Ok((
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, cookie(&app, "", 0))],
    )
        .into_response())
}

async fn me(SignedIn(account): SignedIn) -> Json<Account> {
    Json(account)
}

async fn list(
    State(app): State<App>,
    SignedIn(account): SignedIn,
) -> ApiResult<Json<Vec<OwnedPage>>> {
    Ok(Json(app.db.list(account.workspace_id).await?))
}

async fn create(
    State(app): State<App>,
    SignedIn(account): SignedIn,
    Input(page): Input<Page>,
) -> ApiResult<(StatusCode, Json<OwnedPage>)> {
    page.validate().map_err(ApiError::invalid)?;
    Ok((
        StatusCode::CREATED,
        Json(app.db.create(account.workspace_id, page).await?),
    ))
}

fn id(value: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value).map_err(|_| DbError::Missing.into())
}

async fn get_page(
    State(app): State<App>,
    SignedIn(account): SignedIn,
    Path(value): Path<String>,
) -> ApiResult<Json<OwnedPage>> {
    Ok(Json(app.db.get(account.workspace_id, id(&value)?).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    draft: Page,
    revision: i32,
}

async fn update(
    State(app): State<App>,
    SignedIn(account): SignedIn,
    Path(value): Path<String>,
    Input(edit): Input<Edit>,
) -> ApiResult<Json<OwnedPage>> {
    edit.draft.validate().map_err(ApiError::invalid)?;
    Ok(Json(
        app.db
            .update(account.workspace_id, id(&value)?, edit.draft, edit.revision)
            .await?,
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Publish {
    revision: i32,
    minutes: i64,
}

async fn publish(
    State(app): State<App>,
    SignedIn(account): SignedIn,
    Path(value): Path<String>,
    Input(input): Input<Publish>,
) -> ApiResult<Json<OwnedPage>> {
    let minutes = duration_minutes(input.minutes).map_err(ApiError::invalid)?;
    Ok(Json(
        app.db
            .publish(account.workspace_id, id(&value)?, input.revision, minutes)
            .await?,
    ))
}

async fn revoke(
    State(app): State<App>,
    SignedIn(account): SignedIn,
    Path(value): Path<String>,
) -> ApiResult<Json<OwnedPage>> {
    Ok(Json(
        app.db.revoke(account.workspace_id, id(&value)?).await?,
    ))
}

async fn preview(Input(page): Input<Page>) -> ApiResult<Html<String>> {
    ghost_renderer::render(&page, None, None)
        .map(Html)
        .map_err(ApiError::invalid)
}

fn unavailable(status: StatusCode, text: &str) -> Response {
    (status, Html(format!("<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'><meta name=robots content=noindex><title>Page unavailable · GhostPage</title><style>body{{background:#fbfaf3;color:#203025;font:1.2rem system-ui;padding:10vw}}a{{color:#214b35}}</style><main><h1>{text}</h1><a href='/'>GhostPage</a></main></html>"))).into_response()
}

async fn public(State(app): State<App>, Path(value): Path<String>) -> Response {
    let Ok(slug) = id(&value) else {
        return unavailable(StatusCode::NOT_FOUND, "Page not found.");
    };
    match app.db.public(slug).await {
        Ok(Some(page)) if page.status == "live" => {
            if let (Some(content), Some(expiry)) = (page.content, page.expires_at) {
                if let Ok(html) = ghost_renderer::render(
                    &content.0,
                    Some(&expiry.format("%-d %b %Y, %H:%M").to_string()),
                    Some(&format!("/report/{slug}")),
                ) {
                    return Html(html).into_response();
                }
            }
            unavailable(
                StatusCode::SERVICE_UNAVAILABLE,
                "Page temporarily unavailable.",
            )
        }
        Ok(Some(page)) if matches!(page.status.as_str(), "expired" | "revoked") => {
            unavailable(StatusCode::GONE, "This page is no longer available.")
        }
        Ok(_) => unavailable(StatusCode::NOT_FOUND, "Page not found."),
        Err(_) => unavailable(
            StatusCode::SERVICE_UNAVAILABLE,
            "Page temporarily unavailable.",
        ),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReportInput {
    slug: Uuid,
    category: String,
    detail: String,
}

async fn report(State(app): State<App>, Input(input): Input<ReportInput>) -> ApiResult<StatusCode> {
    app.report_limit.take()?;
    required(&input.detail, 800).map_err(ApiError::invalid)?;
    if !matches!(input.category.as_str(), "phishing" | "harassment" | "other") {
        return Err(ApiError::invalid("Choose a report category."));
    }
    app.db
        .report(input.slug, &input.category, &input.detail)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

struct Moderator;
impl FromRequestParts<App> for Moderator {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, app: &App) -> ApiResult<Self> {
        let configured = app
            .moderator
            .ok_or_else(|| ApiError::from(DbError::Missing))?;
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .filter(|v| v.len() <= 128)
            .ok_or_else(ApiError::unauthenticated)?;
        if !bool::from(configured.ct_eq(&hash(token))) {
            return Err(ApiError::unauthenticated());
        }
        Ok(Self)
    }
}

async fn reports(
    State(app): State<App>,
    _: Moderator,
) -> ApiResult<Json<Vec<ghost_infrastructure::Report>>> {
    Ok(Json(app.db.reports().await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModerationInput {
    action: ModerationAction,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ModerationAction {
    Revoke,
    Dismiss,
}

async fn moderate(
    State(app): State<App>,
    _: Moderator,
    Path(value): Path<String>,
    Input(input): Input<ModerationInput>,
) -> ApiResult<StatusCode> {
    app.db
        .moderate(
            id(&value)?,
            matches!(input.action, ModerationAction::Revoke),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn config(State(app): State<App>) -> Json<serde_json::Value> {
    Json(json!({"aiAvailable": app.gemini.is_some(), "googleAvailable": app.google.is_some()}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Generate {
    prompt: String,
}

async fn generate(
    State(app): State<App>,
    SignedIn(account): SignedIn,
    Input(input): Input<Generate>,
) -> ApiResult<Json<Page>> {
    let provider = app.gemini.as_ref().ok_or(ApiError(
        StatusCode::SERVICE_UNAVAILABLE,
        "ai_unconfigured",
        "AI generation is unavailable on this deployment.",
    ))?;
    required(&input.prompt, 1200).map_err(ApiError::invalid)?;
    let _permit = app.ai_slots.try_acquire().map_err(|_| ApiError::busy())?;
    let day = Utc::now().date_naive();
    app.db.reserve_ai(account.workspace_id, day).await?;
    match provider.generate(&input.prompt).await {
        Ok(page) => Ok(Json(page)),
        Err(_) => {
            if app.db.refund_ai(account.workspace_id, day).await.is_err() {
                tracing::warn!("Could not refund AI quota");
            }
            Err(ApiError(
                StatusCode::BAD_GATEWAY,
                "ai_provider",
                "The AI provider could not generate a draft. Try again later.",
            ))
        }
    }
}

async fn ready(State(app): State<App>) -> StatusCode {
    if sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&app.db.0)
        .await
        .is_ok()
    {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    }
}

async fn api_not_found() -> ApiError {
    DbError::Missing.into()
}

async fn protect(State(app): State<App>, request: Request, next: Next) -> Response {
    let path = request.uri().path();
    let public = path == "/p" || path.starts_with("/p/");
    let api = path.starts_with("/api/");
    let preview = path == "/api/preview";
    let admin = path.starts_with("/api/admin/");
    let assets = path.starts_with("/assets/");
    let authenticated_screen = path.starts_with("/dashboard")
        || matches!(path, "/login" | "/register" | "/editor")
        || path.starts_with("/report/");
    let mutation = matches!(*request.method(), Method::POST | Method::PATCH);
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok());
    let (required_origin, marker) = (
        origin.is_none_or(|value| value == app.origin),
        request
            .headers()
            .get("x-ghostpage")
            .is_some_and(|value| value == "1"),
    );
    let mut response = if api && mutation && !admin && (!required_origin || !marker) {
        ApiError(
            StatusCode::FORBIDDEN,
            "invalid_origin",
            "The request failed its origin check.",
        )
        .into_response()
    } else {
        next.run(request).await
    };
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    if !assets {
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static(if public || api || authenticated_screen {
                "private, no-store, max-age=0"
            } else {
                "no-cache"
            }),
        );
    } else if response_is_asset(headers) {
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
    }
    if public || api || authenticated_screen {
        headers.insert(
            "x-robots-tag",
            HeaderValue::from_static("noindex, nofollow, noarchive"),
        );
    }
    let csp = if public || preview {
        "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; object-src 'none'; frame-ancestors 'none'; form-action 'none'"
    } else {
        "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; object-src 'none'; base-uri 'none'; frame-src 'self'; frame-ancestors 'none'; form-action 'self'"
    };
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(csp),
    );
    if app.secure {
        headers.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000"),
        );
    }
    response
}

fn response_is_asset(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| !v.starts_with("text/html"))
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let configured_url = env::var("APP_URL").unwrap_or_else(|_| "http://localhost:18770".into());
    let url = Url::parse(&configured_url).context("APP_URL must be a valid origin")?;
    let secure = url.scheme() == "https";
    ensure!(
        url.path() == "/"
            && url.query().is_none()
            && url.fragment().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && (secure
                || (url.scheme() == "http"
                    && matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")))),
        "APP_URL must be an HTTPS origin, or HTTP on loopback for development"
    );
    let port = env::var("PORT")
        .unwrap_or_else(|_| "18770".into())
        .parse::<u16>()
        .context("Invalid PORT")?;
    let max = env::var("DATABASE_MAX_CONNECTIONS")
        .unwrap_or_else(|_| "12".into())
        .parse::<u32>()
        .context("Invalid DATABASE_MAX_CONNECTIONS")?;
    ensure!(
        (2..=40).contains(&max),
        "DATABASE_MAX_CONNECTIONS must be between 2 and 40"
    );
    let db = Db::connect(
        &env::var("DATABASE_URL").context("DATABASE_URL is required")?,
        max,
    )
    .await
    .context("PostgreSQL connection failed")?;
    db.migrate().await.context("PostgreSQL migration failed")?;
    let moderator = env::var("GHOST_MODERATOR_TOKEN")
        .ok()
        .filter(|v| !v.is_empty());
    ensure!(
        moderator
            .as_ref()
            .is_none_or(|value| (32..=128).contains(&value.len())
                && value.bytes().all(|b| b.is_ascii_graphic())),
        "GHOST_MODERATOR_TOKEN must be 32–128 visible ASCII characters"
    );
    let gemini = match (
        env::var("GOOGLE_GENERATIVE_AI_API_KEY")
            .ok()
            .filter(|v| !v.is_empty()),
        env::var("AI_DEFAULT_MODEL").ok().filter(|v| !v.is_empty()),
    ) {
        (Some(key), Some(model)) => {
            Some(Gemini::new(key, model).context("Invalid Gemini configuration")?)
        }
        (None, _) => None,
        _ => anyhow::bail!("AI_DEFAULT_MODEL is required with a Gemini key"),
    };
    let app = App {
        db,
        secure,
        origin: url.origin().ascii_serialization(),
        moderator: moderator.as_deref().map(hash),
        gemini,
        google: google::GoogleAuth::from_env(&url)?,
        dummy_hash: Arc::new(
            password_hash("startup-only dummy password")
                .map_err(|_| anyhow::anyhow!("Password hashing setup failed"))?,
        ),
        password_slots: Arc::new(Semaphore::new(3)),
        ai_slots: Arc::new(Semaphore::new(4)),
        auth_limit: Limiter::new(60, 30),
        report_limit: Limiter::new(60, 40),
    };
    let web_dir = env::var("WEB_DIR").unwrap_or_else(|_| "web/dist".into());
    ensure!(
        std::path::Path::new(&web_dir).join("index.html").is_file(),
        "Build the frontend and set WEB_DIR to its dist directory"
    );
    let api = Router::new()
        .route("/config", get(config))
        .route("/auth/google/start", post(google::start))
        .route("/auth/google/callback", get(google::callback))
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/me", get(me))
        .route("/pages", get(list).post(create))
        .route("/pages/{id}", get(get_page).patch(update))
        .route("/pages/{id}/publish", post(publish))
        .route("/pages/{id}/revoke", post(revoke))
        .route("/preview", post(preview))
        .route("/ai/generate", post(generate))
        .route("/abuse/report", post(report))
        .route("/admin/reports", get(reports))
        .route("/admin/reports/{id}", post(moderate))
        .fallback(api_not_found);
    let published = Router::new()
        .route("/{slug}", get(public))
        .fallback(|| async { unavailable(StatusCode::NOT_FOUND, "Page not found.") });
    let router = Router::new()
        .nest("/api", api)
        .nest("/p", published)
        .route("/healthz", get(|| async { StatusCode::OK }))
        .route("/readyz", get(ready))
        .nest_service("/assets", ServeDir::new(format!("{web_dir}/assets")))
        .fallback_service(
            ServeDir::new(&web_dir).fallback(ServeFile::new(format!("{web_dir}/index.html"))),
        )
        .layer(DefaultBodyLimit::max(196_608))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::GATEWAY_TIMEOUT,
            Duration::from_secs(32),
        ))
        .layer(middleware::from_fn_with_state(app.clone(), protect))
        .with_state(app);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!(port, "GhostPage listening");
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}

async fn shutdown() {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("SIGTERM handler");
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = terminate.recv() => {} }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}
