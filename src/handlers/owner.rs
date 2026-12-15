use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use rusqlite::params;
use serde::Deserialize;

use crate::{
    auth::AuthUser,
    db::{counts, load_private_user, now_ms, row_to_inbox_item},
    error::{json_payload, ApiError, ApiJson},
    models::{
        validate_accent, validate_answer, validate_avatar, validate_bio, validate_display_name,
        validate_prompt, InboxItem, InboxResponse, PrivateUser,
    },
    AppState,
};

#[derive(Debug, Default, Deserialize)]
pub struct UpdateMeReq {
    pub display_name: Option<String>,
    pub bio: Option<String>,
    pub prompt: Option<String>,
    pub avatar: Option<String>,
    pub accent: Option<String>,
    pub accepting: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
pub struct InboxQuery {
    pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AnswerReq {
    #[serde(default)]
    pub body: String,
}

pub async fn update_me(
    State(state): State<AppState>,
    user: AuthUser,
    payload: ApiJson<UpdateMeReq>,
) -> Result<Json<PrivateUser>, ApiError> {
    let req = json_payload(payload)?;

    let display_name = match req.display_name {
        Some(value) => Some(
            validate_display_name(&value)
                .map_err(|msg| ApiError::validation("display_name", msg))?,
        ),
        None => None,
    };
    let bio = match req.bio {
        Some(value) => Some(validate_bio(&value).map_err(|msg| ApiError::validation("bio", msg))?),
        None => None,
    };
    let prompt = match req.prompt {
        Some(value) => {
            Some(validate_prompt(&value).map_err(|msg| ApiError::validation("prompt", msg))?)
        }
        None => None,
    };
    let avatar = match req.avatar {
        Some(value) => {
            Some(validate_avatar(&value).map_err(|msg| ApiError::validation("avatar", msg))?)
        }
        None => None,
    };
    let accent = match req.accent {
        Some(value) => {
            Some(validate_accent(&value).map_err(|msg| ApiError::validation("accent", msg))?)
        }
        None => None,
    };
    let accepting = req.accepting;

    let updated = state
        .db
        .run(move |conn| {
            let mut current = load_private_user(conn, &user.id)?.ok_or_else(ApiError::unauthorized)?;
            if let Some(value) = display_name {
                current.display_name = value;
            }
            if let Some(value) = bio {
                current.bio = value;
            }
            if let Some(value) = prompt {
                current.prompt = value;
            }
            if let Some(value) = avatar {
                current.avatar = value;
            }
            if let Some(value) = accent {
                current.accent = value;
            }
            if let Some(value) = accepting {
                current.accepting = value;
            }
            conn.execute(
                "UPDATE users SET display_name = ?1, bio = ?2, prompt = ?3, avatar = ?4, accent = ?5, accepting = ?6 WHERE id = ?7",
                params![
                    &current.display_name,
                    &current.bio,
                    &current.prompt,
                    &current.avatar,
                    &current.accent,
                    current.accepting as i64,
                    &current.id
                ],
            )?;
            Ok(current)
        })
        .await?;

    Ok(Json(updated))
}

pub async fn inbox(
    State(state): State<AppState>,
    user: AuthUser,
    Query(query): Query<InboxQuery>,
) -> Result<Json<InboxResponse>, ApiError> {
    let status = query
        .status
        .unwrap_or_else(|| "all".to_string())
        .trim()
        .to_ascii_lowercase();
    if !matches!(status.as_str(), "pending" | "published" | "all") {
        return Err(ApiError::validation(
            "status",
            "Status must be pending, published, or all.",
        ));
    }

    let response = state
        .db
        .run(move |conn| {
            let sql = match status.as_str() {
                "pending" => {
                    "SELECT id, body, answer, status, created_at, answered_at FROM questions
                     WHERE user_id = ?1 AND status = 'pending' ORDER BY created_at DESC, rowid DESC LIMIT 300"
                }
                "published" => {
                    "SELECT id, body, answer, status, created_at, answered_at FROM questions
                     WHERE user_id = ?1 AND status = 'answered' ORDER BY answered_at DESC, rowid DESC LIMIT 300"
                }
                _ => {
                    "SELECT id, body, answer, status, created_at, answered_at FROM questions
                     WHERE user_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT 300"
                }
            };
            let mut stmt = conn.prepare(sql)?;
            let rows = stmt.query_map(params![&user.id], row_to_inbox_item)?;
            let items = rows.collect::<Result<Vec<_>, _>>()?;
            let (pending, published) = counts(conn, &user.id)?;
            Ok(InboxResponse {
                items,
                pending,
                published,
            })
        })
        .await?;

    Ok(Json(response))
}

pub async fn answer_question(
    State(state): State<AppState>,
    user: AuthUser,
    Path(question_id): Path<String>,
    payload: ApiJson<AnswerReq>,
) -> Result<Json<InboxItem>, ApiError> {
    let req = json_payload(payload)?;
    let answer = validate_answer(&req.body).map_err(|msg| ApiError::validation("body", msg))?;
    let now = now_ms();

    let item = state
        .db
        .run(move |conn| {
            let changed = conn.execute(
                "UPDATE questions SET answer = ?1, status = 'answered', answered_at = ?2
                 WHERE id = ?3 AND user_id = ?4 AND status = 'pending'",
                params![&answer, now, &question_id, &user.id],
            )?;
            if changed == 0 {
                return Err(ApiError::not_found(
                    "That question is no longer in your inbox.",
                ));
            }
            let item = conn.query_row(
                "SELECT id, body, answer, status, created_at, answered_at FROM questions
                 WHERE id = ?1 AND user_id = ?2",
                params![&question_id, &user.id],
                row_to_inbox_item,
            )?;
            Ok(item)
        })
        .await?;

    Ok(Json(item))
}

pub async fn delete_question(
    State(state): State<AppState>,
    user: AuthUser,
    Path(question_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let changed = state
        .db
        .run(move |conn| {
            let changed = conn.execute(
                "DELETE FROM questions WHERE id = ?1 AND user_id = ?2",
                params![&question_id, &user.id],
            )?;
            Ok(changed)
        })
        .await?;

    if changed == 0 {
        return Err(ApiError::not_found("That question no longer exists."));
    }
    Ok(StatusCode::NO_CONTENT)
}
