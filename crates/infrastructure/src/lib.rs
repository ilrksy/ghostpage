use chrono::{DateTime, Utc};
use ghost_domain::Page;
use serde::Serialize;
use sqlx::{postgres::PgPoolOptions, types::Json, PgPool};
use std::time::Duration;
use uuid::Uuid;

#[derive(Clone)]
pub struct Db(pub PgPool);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sql(#[from] sqlx::Error),
    #[error("Record not found.")]
    Missing,
    #[error("The draft changed. Reload it before continuing.")]
    Conflict,
    #[error("This page cannot be published again.")]
    Revoked,
    #[error("You reached your current limit.")]
    Limit,
    #[error("An account already uses this email.")]
    Email,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: Uuid,
    pub email: String,
    pub workspace_id: Uuid,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct OwnedPage {
    pub id: Uuid,
    pub slug: Uuid,
    pub draft: Json<Page>,
    pub revision: i32,
    pub status: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
pub struct PublicPage {
    pub status: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub content: Option<Json<Page>>,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub id: Uuid,
    pub slug: Uuid,
    pub category: String,
    pub detail: String,
    pub created_at: DateTime<Utc>,
}

const COLUMNS: &str = "id,slug,draft,revision,CASE WHEN status='live' AND expires_at<=clock_timestamp() THEN 'expired' ELSE status END AS status,expires_at,updated_at";

impl Db {
    pub async fn connect(url: &str, max: u32) -> Result<Self, sqlx::Error> {
        let pool = PgPoolOptions::new()
            .max_connections(max)
            .acquire_timeout(Duration::from_secs(4))
            .after_connect(|conn, _| {
                Box::pin(async {
                    sqlx::query("SET statement_timeout TO '5s';")
                        .execute(&mut *conn)
                        .await?;
                    sqlx::query("SET idle_in_transaction_session_timeout TO '8s';")
                        .execute(conn)
                        .await?;
                    Ok(())
                })
            })
            .connect(url)
            .await?;
        Ok(Self(pool))
    }

    pub async fn migrate(&self) -> Result<(), sqlx::migrate::MigrateError> {
        sqlx::migrate!("../../migrations").run(&self.0).await
    }

    pub async fn register(
        &self,
        email: &str,
        password_hash: &str,
        token: &[u8],
    ) -> Result<Account, Error> {
        let mut tx = self.0.begin().await?;
        let id: Uuid = sqlx::query_scalar("INSERT INTO users(email,password_hash) VALUES($1,$2) ON CONFLICT(email) DO NOTHING RETURNING id")
            .bind(email).bind(password_hash).fetch_optional(&mut *tx).await?.ok_or(Error::Email)?;
        let workspace_id =
            sqlx::query_scalar("INSERT INTO workspaces(owner_id) VALUES($1) RETURNING id")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
        sqlx::query("INSERT INTO sessions VALUES($1,$2,clock_timestamp()+interval '7 days')")
            .bind(token)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(Account {
            id,
            email: email.into(),
            workspace_id,
        })
    }

    pub async fn credentials(&self, email: &str) -> Result<Option<(Uuid, String)>, Error> {
        Ok(
            sqlx::query_as("SELECT id,password_hash FROM users WHERE email=$1")
                .bind(email)
                .fetch_optional(&self.0)
                .await?,
        )
    }

    pub async fn rotate_session(
        &self,
        id: Uuid,
        token: &[u8],
        previous: Option<Vec<u8>>,
    ) -> Result<(), Error> {
        let mut tx = self.0.begin().await?;
        if let Some(hash) = previous {
            sqlx::query("DELETE FROM sessions WHERE token_hash=$1")
                .bind(hash)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("INSERT INTO sessions VALUES($1,$2,clock_timestamp()+interval '7 days')")
            .bind(token)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn session(&self, token: &[u8]) -> Result<Option<Account>, Error> {
        Ok(sqlx::query_as("SELECT u.id,u.email,w.id AS workspace_id FROM sessions s JOIN users u ON s.user_id=u.id JOIN workspaces w ON w.owner_id=u.id WHERE s.token_hash=$1 AND s.expires_at>clock_timestamp()")
            .bind(token).fetch_optional(&self.0).await?)
    }

    pub async fn clear_session(&self, token: &[u8]) -> Result<(), Error> {
        sqlx::query("DELETE FROM sessions WHERE token_hash=$1")
            .bind(token)
            .execute(&self.0)
            .await?;
        Ok(())
    }

    pub async fn list(&self, workspace: Uuid) -> Result<Vec<OwnedPage>, Error> {
        Ok(sqlx::query_as(&format!("SELECT {COLUMNS} FROM pages WHERE workspace_id=$1 ORDER BY updated_at DESC,id LIMIT 50"))
            .bind(workspace).fetch_all(&self.0).await?)
    }

    pub async fn create(&self, workspace: Uuid, page: Page) -> Result<OwnedPage, Error> {
        let mut tx = self.0.begin().await?;
        sqlx::query("SELECT id FROM workspaces WHERE id=$1 FOR UPDATE")
            .bind(workspace)
            .fetch_one(&mut *tx)
            .await?;
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM pages WHERE workspace_id=$1")
            .bind(workspace)
            .fetch_one(&mut *tx)
            .await?;
        if count >= 50 {
            return Err(Error::Limit);
        }
        let page = sqlx::query_as(&format!(
            "INSERT INTO pages(workspace_id,draft) VALUES($1,$2) RETURNING {COLUMNS}"
        ))
        .bind(workspace)
        .bind(Json(page))
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(page)
    }

    pub async fn get(&self, workspace: Uuid, id: Uuid) -> Result<OwnedPage, Error> {
        sqlx::query_as(&format!(
            "SELECT {COLUMNS} FROM pages WHERE workspace_id=$1 AND id=$2"
        ))
        .bind(workspace)
        .bind(id)
        .fetch_optional(&self.0)
        .await?
        .ok_or(Error::Missing)
    }

    pub async fn update(
        &self,
        workspace: Uuid,
        id: Uuid,
        page: Page,
        revision: i32,
    ) -> Result<OwnedPage, Error> {
        let updated = sqlx::query_as(&format!("UPDATE pages SET draft=$1,revision=revision+1,updated_at=clock_timestamp() WHERE workspace_id=$2 AND id=$3 AND revision=$4 AND status<>'revoked' RETURNING {COLUMNS}"))
            .bind(Json(page)).bind(workspace).bind(id).bind(revision).fetch_optional(&self.0).await?;
        if let Some(page) = updated {
            return Ok(page);
        }
        let existing = self.get(workspace, id).await?;
        Err(if existing.status == "revoked" {
            Error::Revoked
        } else {
            Error::Conflict
        })
    }

    pub async fn publish(
        &self,
        workspace: Uuid,
        id: Uuid,
        revision: i32,
        minutes: i64,
    ) -> Result<OwnedPage, Error> {
        let mut tx = self.0.begin().await?;
        sqlx::query("SELECT id FROM workspaces WHERE id=$1 FOR UPDATE")
            .bind(workspace)
            .fetch_one(&mut *tx)
            .await?;
        let page: OwnedPage = sqlx::query_as(&format!(
            "SELECT {COLUMNS} FROM pages WHERE id=$1 AND workspace_id=$2 FOR UPDATE"
        ))
        .bind(id)
        .bind(workspace)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Error::Missing)?;
        if page.status == "revoked" {
            return Err(Error::Revoked);
        }
        if page.revision != revision {
            return Err(Error::Conflict);
        }
        let other_live: i64 = sqlx::query_scalar("SELECT count(*) FROM pages WHERE workspace_id=$1 AND id<>$2 AND status='live' AND expires_at>clock_timestamp()")
            .bind(workspace).bind(id).fetch_one(&mut *tx).await?;
        if other_live >= 3 {
            return Err(Error::Limit);
        }
        let version: Uuid = sqlx::query_scalar("INSERT INTO page_versions(page_id,version_number,content) SELECT $1,COALESCE(MAX(version_number),0)+1,$2 FROM page_versions WHERE page_id=$1 RETURNING id")
            .bind(id).bind(page.draft).fetch_one(&mut *tx).await?;
        let published = sqlx::query_as(&format!("UPDATE pages SET status='live',expires_at=clock_timestamp()+$1*interval '1 minute',published_version=$2,updated_at=clock_timestamp(),revision=revision+1 WHERE id=$3 RETURNING {COLUMNS}"))
            .bind(minutes as f64).bind(version).bind(id).fetch_one(&mut *tx).await?;
        sqlx::query("INSERT INTO audit_logs (workspace_id,actor,action,resource_id) VALUES ($1,'owner','page.published',$2)").bind(workspace).bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(published)
    }

    pub async fn revoke(&self, workspace: Uuid, id: Uuid) -> Result<OwnedPage, Error> {
        let mut tx = self.0.begin().await?;
        let page: OwnedPage = sqlx::query_as(&format!(
            "SELECT {COLUMNS} FROM pages WHERE workspace_id=$1 AND id=$2 FOR UPDATE"
        ))
        .bind(workspace)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Error::Missing)?;
        if page.status == "revoked" {
            return Ok(page);
        }
        if page.status == "draft" {
            return Err(Error::Missing);
        }
        let page = sqlx::query_as(&format!("UPDATE pages SET status='revoked',revision=revision+1,updated_at=clock_timestamp() WHERE id=$1 RETURNING {COLUMNS}"))
            .bind(id).fetch_one(&mut *tx).await?;
        sqlx::query("INSERT INTO audit_logs (workspace_id,actor,action,resource_id) VALUES ($1,'owner','page.revoked',$2)").bind(workspace).bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(page)
    }

    pub async fn public(&self, slug: Uuid) -> Result<Option<PublicPage>, Error> {
        Ok(sqlx::query_as("WITH gate AS MATERIALIZED (
            SELECT id,published_version,expires_at,CASE WHEN status='live' AND expires_at<=statement_timestamp() THEN 'expired' ELSE status END AS status FROM pages WHERE slug=$1
          )
          SELECT g.status,CASE WHEN g.status='live' THEN g.expires_at END AS expires_at,v.content
          FROM gate g LEFT JOIN page_versions v ON g.status='live' AND v.page_id=g.id AND v.id=g.published_version")
            .bind(slug).fetch_optional(&self.0).await?)
    }

    pub async fn report(&self, slug: Uuid, category: &str, detail: &str) -> Result<(), Error> {
        let mut tx = self.0.begin().await?;
        let id: Uuid = sqlx::query_scalar(
            "SELECT id FROM pages WHERE slug=$1 AND published_version IS NOT NULL FOR UPDATE",
        )
        .bind(slug)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Error::Missing)?;
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM abuse_reports WHERE page_id=$1 AND created_at>clock_timestamp()-interval '1 hour'")
            .bind(id).fetch_one(&mut *tx).await?;
        if count >= 10 {
            return Err(Error::Limit);
        }
        sqlx::query("INSERT INTO abuse_reports(page_id,category,detail) VALUES($1,$2,$3)")
            .bind(id)
            .bind(category)
            .bind(detail)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn reports(&self) -> Result<Vec<Report>, Error> {
        Ok(sqlx::query_as("SELECT r.id,p.slug,r.category,r.detail,r.created_at FROM abuse_reports r JOIN pages p ON p.id=r.page_id WHERE r.status='open' ORDER BY r.created_at LIMIT 100").fetch_all(&self.0).await?)
    }

    pub async fn moderate(&self, id: Uuid, revoke: bool) -> Result<(), Error> {
        let mut tx = self.0.begin().await?;
        let page = sqlx::query_scalar::<_, Uuid>(
            "UPDATE abuse_reports SET status=$2 WHERE id=$1 AND status='open' RETURNING page_id",
        )
        .bind(id)
        .bind(if revoke { "resolved" } else { "dismissed" })
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Error::Missing)?;
        let workspace: Uuid = if revoke {
            sqlx::query_scalar("UPDATE pages SET status='revoked',revision=revision+1,updated_at=clock_timestamp() WHERE id=$1 RETURNING workspace_id").bind(page).fetch_one(&mut *tx).await?
        } else {
            sqlx::query_scalar("SELECT workspace_id FROM pages WHERE id=$1")
                .bind(page)
                .fetch_one(&mut *tx)
                .await?
        };
        sqlx::query("INSERT INTO audit_logs (workspace_id,actor,action,resource_id) VALUES ($1,'moderator',$2,$3)").bind(workspace)
            .bind(if revoke { "report.revoked" } else { "report.dismissed" }).bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn reserve_ai(&self, workspace: Uuid, day: chrono::NaiveDate) -> Result<(), Error> {
        let result = sqlx::query("INSERT INTO ai_quota VALUES($1,$2,1) ON CONFLICT(workspace_id,usage_day) DO UPDATE SET used=ai_quota.used+1 WHERE ai_quota.used<3")
            .bind(workspace).bind(day).execute(&self.0).await?;
        if result.rows_affected() == 0 {
            return Err(Error::Limit);
        }
        Ok(())
    }

    pub async fn refund_ai(&self, workspace: Uuid, day: chrono::NaiveDate) -> Result<(), Error> {
        sqlx::query(
            "UPDATE ai_quota SET used=GREATEST(0,used-1) WHERE workspace_id=$1 AND usage_day=$2",
        )
        .bind(workspace)
        .bind(day)
        .execute(&self.0)
        .await?;
        Ok(())
    }

    pub async fn prune(&self) -> Result<(), Error> {
        sqlx::query("DELETE FROM sessions WHERE expires_at<=clock_timestamp()")
            .execute(&self.0)
            .await?;
        sqlx::query("DELETE FROM ai_quota WHERE usage_day < (clock_timestamp() AT TIME ZONE 'UTC')::date-30").execute(&self.0).await?;
        Ok(())
    }
}
