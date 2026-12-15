use super::{
    canonical_email, cookie, current_session, hash, new_token, read_cookie, signed_cookie,
    ApiError, ApiResult, App, Input,
};
use anyhow::{ensure, Context};
use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Redirect, Response},
    Json,
};
use ghost_infrastructure::{Error as DbError, GoogleAttempt};
use openidconnect::{
    core::{CoreClient, CoreProviderMetadata},
    reqwest, AuthType, AuthorizationCode, ClientId, ClientSecret, IssuerUrl, Nonce,
    PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, TokenResponse,
};
use serde::Deserialize;
use serde_json::json;
use std::{env, time::Duration};
use url::Url;

const GOOGLE_ISSUER: &str = "https://accounts.google.com";
const GOOGLE_AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth";

#[derive(Clone)]
pub struct GoogleAuth {
    client_id: ClientId,
    client_secret: ClientSecret,
    callback: RedirectUrl,
    http: reqwest::Client,
}

struct Identity {
    subject: String,
    email: String,
}

impl GoogleAuth {
    pub fn from_env(origin: &Url) -> anyhow::Result<Option<Self>> {
        let id = env::var("GOOGLE_OAUTH_CLIENT_ID").unwrap_or_default();
        let secret = env::var("GOOGLE_OAUTH_CLIENT_SECRET").unwrap_or_default();
        if id.trim().is_empty() && secret.trim().is_empty() {
            return Ok(None);
        }
        ensure!(
            id.ends_with(".apps.googleusercontent.com")
                && id.len() <= 256
                && id.bytes().all(|byte| byte.is_ascii_graphic())
                && !secret.trim().is_empty(),
            "Set a Google web OAuth client ID and client secret together",
        );
        Ok(Some(Self {
            client_id: ClientId::new(id),
            client_secret: ClientSecret::new(secret),
            callback: RedirectUrl::from_url(origin.join("/api/auth/google/callback")?),
            http: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(3))
                .timeout(Duration::from_secs(7))
                .build()?,
        }))
    }

    fn authorize_url(&self, state: &str, nonce: &Nonce, challenge: &PkceCodeChallenge) -> Url {
        let mut url = Url::parse(GOOGLE_AUTHORIZE).expect("hard-coded Google authorization URL");
        url.query_pairs_mut().extend_pairs([
            ("response_type", "code"),
            ("client_id", self.client_id.as_str()),
            ("redirect_uri", self.callback.as_str()),
            ("scope", "openid email"),
            ("state", state),
            ("nonce", nonce.secret()),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("prompt", "select_account"),
        ]);
        url
    }

    async fn verify(&self, code: String, attempt: &GoogleAttempt) -> anyhow::Result<Identity> {
        let provider =
            CoreProviderMetadata::discover_async(IssuerUrl::new(GOOGLE_ISSUER.into())?, &self.http)
                .await
                .context("Google discovery failed")?;
        let client = CoreClient::from_provider_metadata(
            provider,
            self.client_id.clone(),
            Some(self.client_secret.clone()),
        )
        .set_auth_type(AuthType::RequestBody)
        .set_redirect_uri(self.callback.clone());
        let response = client
            .exchange_code(AuthorizationCode::new(code))?
            .set_pkce_verifier(PkceCodeVerifier::new(attempt.verifier.clone()))
            .request_async(&self.http)
            .await
            .context("Google code exchange failed")?;
        let id_token = response.id_token().context("No Google ID token")?;
        let claims = id_token
            .claims(
                &client.id_token_verifier(),
                &Nonce::new(attempt.nonce.clone()),
            )
            .context("Google ID token verification failed")?;
        ensure!(
            claims.email_verified() == Some(true),
            "Google email is unverified"
        );
        let email = claims
            .email()
            .and_then(|value| canonical_email(value.as_str()))
            .context("Missing or invalid Google email")?;
        let subject = claims.subject().as_str();
        ensure!(
            !subject.is_empty() && subject.len() <= 255 && subject.is_ascii(),
            "Invalid Google subject"
        );
        Ok(Identity {
            subject: subject.into(),
            email,
        })
    }
}

fn browser_cookie(app: &App) -> &'static str {
    if app.secure {
        "__Host-ghostpage-google"
    } else {
        "ghostpage-google"
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Start {
    #[serde(default)]
    resume_editor: bool,
    #[serde(default)]
    connect: bool,
}

pub async fn start(
    State(app): State<App>,
    headers: HeaderMap,
    Input(input): Input<Start>,
) -> ApiResult<Response> {
    let google = app.google.as_ref().ok_or(ApiError(
        StatusCode::SERVICE_UNAVAILABLE,
        "google_unconfigured",
        "Google sign-in is unavailable on this deployment.",
    ))?;
    app.auth_limit.take()?;
    let link_user_id = if input.connect {
        let session = current_session(&app, &headers).ok_or_else(ApiError::unauthenticated)?;
        let account = app
            .db
            .session(&session)
            .await?
            .ok_or_else(ApiError::unauthenticated)?;
        Some(account.id)
    } else {
        None
    };

    let state = new_token()?;
    let browser_token = new_token()?;
    let nonce = Nonce::new_random();
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let url = google.authorize_url(&state, &nonce, &challenge);
    app.db
        .save_google_attempt(
            &hash(&state),
            &hash(&browser_token),
            GoogleAttempt {
                nonce: nonce.secret().into(),
                verifier: verifier.secret().into(),
                resume_editor: input.resume_editor,
                link_user_id,
            },
        )
        .await?;
    Ok((
        [(
            header::SET_COOKIE,
            signed_cookie(&app, browser_cookie(&app), &browser_token, 600),
        )],
        Json(json!({"url": url.as_str()})),
    )
        .into_response())
}

#[derive(Deserialize)]
pub struct Callback {
    state: Option<String>,
    code: Option<String>,
    error: Option<String>,
}

fn finish(app: &App, target: &str, session: Option<&str>) -> Response {
    let mut response = Redirect::to(target).into_response();
    response.headers_mut().append(
        header::SET_COOKIE,
        signed_cookie(app, browser_cookie(app), "", 0),
    );
    if let Some(session) = session {
        response
            .headers_mut()
            .append(header::SET_COOKIE, cookie(app, session, 604800));
    }
    response
}

fn error_redirect(app: &App, attempt: &GoogleAttempt, reason: &str) -> Response {
    let path = if attempt.link_user_id.is_some() {
        "/dashboard/settings"
    } else {
        "/login"
    };
    let editor = if attempt.resume_editor {
        "&next=editor"
    } else {
        ""
    };
    finish(app, &format!("{path}?google={reason}{editor}"), None)
}

pub async fn callback(
    State(app): State<App>,
    headers: HeaderMap,
    Query(query): Query<Callback>,
) -> ApiResult<Response> {
    let google = app.google.as_ref().ok_or(ApiError(
        StatusCode::SERVICE_UNAVAILABLE,
        "google_unconfigured",
        "Google sign-in is unavailable on this deployment.",
    ))?;
    let Some(state) = query
        .state
        .as_deref()
        .filter(|state| state.len() == 64 && state.bytes().all(|byte| byte.is_ascii_hexdigit()))
    else {
        return Ok(Redirect::to("/login?google=expired").into_response());
    };
    let Some(browser_hash) = read_cookie(&headers, browser_cookie(&app)) else {
        return Ok(Redirect::to("/login?google=expired").into_response());
    };
    let Some(attempt) = app
        .db
        .take_google_attempt(&hash(state), &browser_hash)
        .await?
    else {
        return Ok(Redirect::to("/login?google=expired").into_response());
    };
    if query.error.is_some() {
        return Ok(error_redirect(&app, &attempt, "cancelled"));
    }
    let Some(code) = query
        .code
        .filter(|code| !code.is_empty() && code.len() <= 2048)
    else {
        return Ok(error_redirect(&app, &attempt, "failed"));
    };
    let identity = match google.verify(code, &attempt).await {
        Ok(identity) => identity,
        Err(_) => {
            tracing::warn!("Google sign-in could not be verified");
            return Ok(error_redirect(&app, &attempt, "failed"));
        }
    };
    let key = new_token()?;
    let previous = current_session(&app, &headers);
    match app
        .db
        .google_sign_in(
            &identity.subject,
            &identity.email,
            attempt.link_user_id,
            &hash(&key),
            previous.as_ref().map(|digest| digest.as_slice()),
        )
        .await
    {
        Ok(()) => {
            let target = if attempt.link_user_id.is_some() {
                "/dashboard/settings?google=connected"
            } else if attempt.resume_editor {
                "/editor"
            } else {
                "/dashboard"
            };
            Ok(finish(&app, target, Some(&key)))
        }
        Err(DbError::Email) => Ok(error_redirect(&app, &attempt, "existing")),
        Err(DbError::GoogleAlreadyLinked) => Ok(error_redirect(&app, &attempt, "linked")),
        Err(DbError::GoogleLinkSessionEnded) => Ok(error_redirect(&app, &attempt, "expired")),
        Err(error) => Err(error.into()),
    }
}
