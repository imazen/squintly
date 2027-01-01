//! Persistent runtime lifecycle state for studies (`draft` / `live` / `paused` / `archived`).
//!
//! Compile-time defaults live on [`crate::studies::Study`]. Rows in
//! `study_states` override a study's status and bump its effective `updated_at`
//! date without requiring a redeploy; every change is appended to
//! `study_state_events` for auditability.

use std::collections::HashMap;

use sqlx::SqlitePool;

use crate::handlers::AppError;
use crate::sampling::PairingRule;
use crate::studies::{Study, StudyStatus};

/// Resolved runtime state of a study (compiled default merged with any DB override).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveStudyState {
    pub status: StudyStatus,
    pub updated_at: String,
    pub updated_by: Option<String>,
}

/// Raw override row loaded from `study_states`.
#[derive(Debug, Clone)]
pub struct StudyStateRow {
    pub status: StudyStatus,
    pub updated_at: String,
    pub updated_by: Option<String>,
}

/// Load all persisted overrides keyed by `study_id`.
pub async fn load_overrides(
    pool: &SqlitePool,
) -> Result<HashMap<String, StudyStateRow>, sqlx::Error> {
    let rows: Vec<(String, String, String, Option<String>)> =
        sqlx::query_as("SELECT study_id, status, updated_at, updated_by FROM study_states")
            .fetch_all(pool)
            .await?;
    let mut out = HashMap::with_capacity(rows.len());
    for (study_id, status_str, updated_at, updated_by) in rows {
        if let Some(status) = StudyStatus::parse(&status_str) {
            out.insert(
                study_id,
                StudyStateRow {
                    status,
                    updated_at,
                    updated_by,
                },
            );
        }
    }
    Ok(out)
}

/// Resolve a study's effective state given a preloaded override map.
pub fn resolve(study: &Study, overrides: &HashMap<String, StudyStateRow>) -> EffectiveStudyState {
    match overrides.get(study.id) {
        Some(row) => EffectiveStudyState {
            status: row.status,
            // ISO YYYY-MM-DD strings compare chronologically.
            updated_at: if row.updated_at.as_str() >= study.updated_at {
                row.updated_at.clone()
            } else {
                study.updated_at.to_string()
            },
            updated_by: row.updated_by.clone(),
        },
        None => EffectiveStudyState {
            status: study.default_status,
            updated_at: study.updated_at.to_string(),
            updated_by: None,
        },
    }
}

/// Resolve a single study's effective state directly from SQLite.
pub async fn effective_state(
    pool: &SqlitePool,
    study: &Study,
) -> Result<EffectiveStudyState, sqlx::Error> {
    let row: Option<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT status, updated_at, updated_by FROM study_states WHERE study_id = ?",
    )
    .bind(study.id)
    .fetch_optional(pool)
    .await?;
    Ok(match row {
        Some((status_str, updated_at, updated_by)) => match StudyStatus::parse(&status_str) {
            Some(status) => EffectiveStudyState {
                status,
                updated_at: if updated_at.as_str() >= study.updated_at {
                    updated_at
                } else {
                    study.updated_at.to_string()
                },
                updated_by,
            },
            None => EffectiveStudyState {
                status: study.default_status,
                updated_at: study.updated_at.to_string(),
                updated_by: None,
            },
        },
        None => EffectiveStudyState {
            status: study.default_status,
            updated_at: study.updated_at.to_string(),
            updated_by: None,
        },
    })
}

/// Enforce that `study` currently accepts participation from this caller.
///
/// - `live`: open to everyone.
/// - `draft`: accessible only to signed-in admins (returns 403 for everyone else).
/// - `paused` and `archived`: blocked for everyone, including admins (returns 409).
pub async fn require_participation(
    pool: &SqlitePool,
    study: &Study,
    is_admin: bool,
) -> Result<EffectiveStudyState, AppError> {
    let eff = effective_state(pool, study).await?;
    match eff.status {
        StudyStatus::Live => Ok(eff),
        StudyStatus::Draft if is_admin => Ok(eff),
        StudyStatus::Draft => Err(AppError::Forbidden(format!(
            "study {:?} is a draft and only accessible to admins",
            study.id
        ))),
        StudyStatus::Paused => Err(AppError::Conflict(format!(
            "study {:?} is paused and not accepting participation",
            study.id
        ))),
        StudyStatus::Archived => Err(AppError::Conflict(format!(
            "study {:?} is archived and closed to participation",
            study.id
        ))),
    }
}

/// Transition a study to `next` status, validating transition rules and logging
/// the change to `study_state_events`.
pub async fn set_status(
    pool: &SqlitePool,
    study: &Study,
    next: StudyStatus,
    actor: &str,
    note: Option<&str>,
) -> Result<EffectiveStudyState, AppError> {
    let current = effective_state(pool, study).await?;
    if current.status == next {
        return Ok(current);
    }
    if !current.status.can_transition_to(next) {
        return Err(AppError::BadRequest(format!(
            "cannot transition study {:?} from {} to {}",
            study.id,
            current.status.as_str(),
            next.as_str()
        )));
    }

    // Refuse to promote a manifest-backed study that has no ingested pairs yet —
    // otherwise visitors immediately land on a 409.
    if next == StudyStatus::Live && study.sampler.pairing == PairingRule::FromManifest {
        let (planned,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM study_pairs WHERE study_id = ?")
                .bind(study.id)
                .fetch_one(pool)
                .await?;
        if planned == 0 {
            return Err(AppError::Conflict(format!(
                "cannot promote study {:?} to live: 0 study_pairs ingested",
                study.id
            )));
        }
    }

    let now = chrono::Utc::now();
    let updated_at = now.format("%Y-%m-%d").to_string();
    let now_ms = now.timestamp_millis();

    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO study_states (study_id, status, updated_at, updated_at_ms, updated_by) \
         VALUES (?, ?, ?, ?, ?) \
         ON CONFLICT(study_id) DO UPDATE SET \
             status = excluded.status, \
             updated_at = excluded.updated_at, \
             updated_at_ms = excluded.updated_at_ms, \
             updated_by = excluded.updated_by",
    )
    .bind(study.id)
    .bind(next.as_str())
    .bind(&updated_at)
    .bind(now_ms)
    .bind(actor)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO study_state_events (study_id, from_status, to_status, changed_at_ms, changed_by, note) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(study.id)
    .bind(current.status.as_str())
    .bind(next.as_str())
    .bind(now_ms)
    .bind(actor)
    .bind(note)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    let eff_updated = if updated_at.as_str() >= study.updated_at {
        updated_at
    } else {
        study.updated_at.to_string()
    };
    Ok(EffectiveStudyState {
        status: next,
        updated_at: eff_updated,
        updated_by: Some(actor.to_string()),
    })
}

/// Resolve the default study for a session with no explicit `study_id`.
///
/// Uses `studies::default_study()` when it is `live`; otherwise falls back to
/// the newest `live` study so pausing/archiving the compiled default genuinely
/// halts it without breaking the rest of the site. Returns 409 if no study is
/// currently `live`.
pub async fn resolve_default_live_study(pool: &SqlitePool) -> Result<&'static Study, AppError> {
    let overrides = load_overrides(pool).await?;
    let def = crate::studies::default_study();
    if resolve(def, &overrides).status == StudyStatus::Live {
        return Ok(def);
    }
    let mut live: Vec<&'static Study> = crate::studies::STUDIES
        .iter()
        .filter(|s| resolve(s, &overrides).status == StudyStatus::Live)
        .collect();
    crate::studies::sort_studies_newest_first(&mut live);
    live.into_iter().next().ok_or_else(|| {
        AppError::Conflict("no live studies are currently accepting participation".into())
    })
}
