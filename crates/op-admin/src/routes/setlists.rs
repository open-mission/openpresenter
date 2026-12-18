use super::{AddToSetlistPayload, RemoveItemPayload, RenameItemPayload, ReorderItemsPayload};
use crate::state::AppState;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use op_core::{Setlist, SetlistSummary};

pub(super) fn setlist_error(error: crate::state::SetlistError) -> (StatusCode, String) {
    use crate::state::SetlistError;
    match error {
        SetlistError::Unavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Banco de dados indisponível".into(),
        ),
        SetlistError::Database(op_db::DbError::SetlistNotFound) => {
            (StatusCode::NOT_FOUND, "Setlist não encontrada".into())
        }
        SetlistError::Database(op_db::DbError::LastSetlist) => (
            StatusCode::CONFLICT,
            "Não é possível excluir a última setlist".into(),
        ),
        SetlistError::Conflict => (
            StatusCode::CONFLICT,
            "A setlist ativa mudou. Atualize a programação.".into(),
        ),
        SetlistError::Database(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Falha ao gravar a setlist".into(),
        ),
    }
}

pub(super) async fn add_to_setlist(
    State(state): State<AppState>,
    Json(payload): Json<AddToSetlistPayload>,
) -> Result<StatusCode, (StatusCode, String)> {
    if let Some(item) = payload.item {
        let details = format!("Item '{}' adicionado à setlist", item.title);
        state.add_media_item(item).await.map_err(setlist_error)?;
        state
            .log_action("setlist_item_added", "setlists", &details, None)
            .await;

        return Ok(StatusCode::OK);
    }

    if let Some(song_id) = payload.song_id {
        let db = state.db.as_ref().ok_or((
            StatusCode::SERVICE_UNAVAILABLE,
            "Banco de dados indisponível".into(),
        ))?;

        let db_guard = db.lock().await;
        match db_guard.get_song(&song_id) {
            Ok(Some(song)) => {
                let media_item = song.into_media_item();
                drop(db_guard);
                state
                    .add_media_item(media_item)
                    .await
                    .map_err(setlist_error)?;
                return Ok(StatusCode::OK);
            }
            Ok(None) => return Err((StatusCode::NOT_FOUND, "Música não encontrada".into())),
            Err(e) => return Err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string())),
        }
    }

    Err((
        StatusCode::BAD_REQUEST,
        "Parâmetro 'song_id' ou 'item' obrigatório".into(),
    ))
}

pub(super) async fn list_setlists(
    State(state): State<AppState>,
) -> Result<Json<Vec<SetlistSummary>>, crate::api_error::ApiError> {
    use crate::api_error::ApiError;
    let db = state.db.as_ref().ok_or_else(ApiError::unavailable)?;
    db.lock().await.list_setlists().map(Json).map_err(|_| {
        ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "setlist_read_failed",
            "Não foi possível ler as setlists.",
        )
    })
}

pub(super) async fn save_setlist(
    State(state): State<AppState>,
    Json(setlist): Json<Setlist>,
) -> Result<(StatusCode, Json<Setlist>), (StatusCode, String)> {
    let saved = state.save_setlist(setlist).await.map_err(setlist_error)?;
    Ok((StatusCode::OK, Json(saved)))
}

pub(super) async fn get_setlist(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Setlist>, (StatusCode, String)> {
    let db = state.db.as_ref().ok_or((
        StatusCode::SERVICE_UNAVAILABLE,
        "Banco de dados indisponível".into(),
    ))?;
    let db_guard = db.lock().await;
    match db_guard.get_setlist(&id) {
        Ok(Some(s)) => Ok(Json(s)),
        Ok(None) => Err((StatusCode::NOT_FOUND, "Setlist não encontrada".into())),
        Err(e) => Err((StatusCode::INTERNAL_SERVER_ERROR, e.to_string())),
    }
}

pub(super) async fn delete_setlist(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    state.delete_setlist(&id).await.map_err(setlist_error)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn activate_setlist(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Setlist>, (StatusCode, String)> {
    let saved = state
        .switch_active_setlist(&id)
        .await
        .map_err(setlist_error)?;
    let details = format!("Setlist '{}' ativada", saved.title);
    state
        .log_action("setlist_activated", "setlists", &details, None)
        .await;
    Ok(Json(saved))
}

pub(super) async fn remove_setlist_item(
    State(state): State<AppState>,
    Json(payload): Json<RemoveItemPayload>,
) -> Result<StatusCode, (StatusCode, String)> {
    if state
        .remove_media_item(&payload.item_id)
        .await
        .map_err(setlist_error)?
    {
        Ok(StatusCode::OK)
    } else {
        Err((
            StatusCode::NOT_FOUND,
            "Item não encontrado na setlist".into(),
        ))
    }
}

pub(super) async fn clear_setlist_items(
    State(state): State<AppState>,
) -> Result<StatusCode, (StatusCode, String)> {
    state
        .clear_active_setlist_items()
        .await
        .map_err(setlist_error)?;
    state
        .log_action(
            "setlist_cleared",
            "setlists",
            "Todos os itens da setlist foram removidos",
            None,
        )
        .await;
    Ok(StatusCode::OK)
}

pub(super) async fn reorder_setlist_items(
    State(state): State<AppState>,
    Json(payload): Json<ReorderItemsPayload>,
) -> Result<StatusCode, (StatusCode, String)> {
    state
        .reorder_media_items(payload.items)
        .await
        .map_err(setlist_error)?;
    Ok(StatusCode::OK)
}

pub(super) async fn rename_setlist_item(
    State(state): State<AppState>,
    Json(payload): Json<RenameItemPayload>,
) -> Result<StatusCode, (StatusCode, String)> {
    if state
        .rename_media_item(&payload.item_id, &payload.new_title)
        .await
        .map_err(setlist_error)?
    {
        Ok(StatusCode::OK)
    } else {
        Err((StatusCode::NOT_FOUND, "Item não encontrado".into()))
    }
}
