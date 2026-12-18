use super::*;

#[tokio::test]
async fn startup_preserves_existing_setlists_and_rejects_broken_items() {
    let mut view = mock_state().session.clone();
    view.is_first_run = false;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.db");
    let db = op_db::Database::open(&path).unwrap();
    let state = AppState::new(view.clone(), OutputsConfig::default(), Some(db)).unwrap();
    assert!(state.media_items.read().await.is_empty());
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute("UPDATE setlists SET id='old',is_active=0", [])
        .unwrap();
    let open = || {
        AppState::new(
            view.clone(),
            OutputsConfig::default(),
            Some(op_db::Database::open(&path).unwrap()),
        )
    };
    assert_eq!(
        open()
            .unwrap()
            .presentation
            .read()
            .await
            .active_setlist_id
            .as_deref(),
        Some("old")
    );
    conn.execute("UPDATE setlists SET items_json='['", [])
        .unwrap();
    assert!(open().is_err());
    let rows: (i64, String) = conn
        .query_row("SELECT COUNT(*),items_json FROM setlists", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(rows, (1, "[".into()));
}

#[tokio::test]
async fn failed_setlist_write_does_not_publish_or_change_items() {
    let (state, _dir) = mock_state_with_db();
    let before = state.media_items.read().await.clone();
    let mut events = state.broadcast_tx.subscribe();
    let conn = rusqlite::Connection::open(&state.session.db_path).unwrap();
    conn.execute_batch("CREATE TRIGGER reject_write BEFORE UPDATE ON setlists BEGIN SELECT RAISE(ABORT,'rejected'); END;").unwrap();
    assert!(state.clear_active_setlist_items().await.is_err());
    assert_eq!(*state.media_items.read().await, before);
    assert_eq!(
        state.active_setlist.read().await.as_ref().unwrap().items,
        before
    );
    assert!(matches!(
        events.try_recv(),
        Err(tokio::sync::broadcast::error::TryRecvError::Empty)
    ));
}

#[tokio::test]
async fn switching_before_queued_edit_protects_successor() {
    let (state, _dir) = mock_state_with_db();
    let mut next = state.active_setlist.read().await.clone().unwrap();
    next.id = "next".into();
    next.is_active = false;
    state.save_setlist(next.clone()).await.unwrap();
    let guard = state.db.as_ref().unwrap().lock().await;
    let (switch, edit, ()) = tokio::join!(biased;
        state.switch_active_setlist("next"),
        state.clear_active_setlist_items(),
        async {drop(guard)}
    );
    assert_eq!(switch.unwrap().id, "next");
    assert!(matches!(edit, Err(state::SetlistError::Conflict)));
    assert_eq!(*state.media_items.read().await, next.items);
    let reopened = op_db::Database::open(std::path::Path::new(&state.session.db_path)).unwrap();
    assert_eq!(
        reopened.get_active_setlist().unwrap().unwrap().items,
        next.items
    );
}

#[tokio::test]
async fn setlist_router_protects_last_and_selects_successor() {
    let (state, _dir) = mock_state_with_db();
    let app = local_router(state.clone());
    let request = |method: &str, path: &str| {
        app.clone().oneshot(
            axum::http::Request::builder()
                .method(method)
                .uri(path)
                .body(axum::body::Body::empty())
                .unwrap(),
        )
    };
    assert_eq!(
        request("POST", "/api/setlists/missing/active")
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    let path = "/api/setlists/setlist-default";
    assert_eq!(
        request("DELETE", path).await.unwrap().status(),
        StatusCode::CONFLICT
    );
    let mut other = state.active_setlist.read().await.clone().unwrap();
    other.id = "other".into();
    other.is_active = false;
    state.save_setlist(other).await.unwrap();
    assert_eq!(
        request("DELETE", path).await.unwrap().status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        state.presentation.read().await.active_setlist_id.as_deref(),
        Some("other")
    );
    assert_eq!(
        request("DELETE", path).await.unwrap().status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn setlist_api_distinguishes_unavailable_empty_and_corrupt() {
    async fn list(state: AppState) -> (StatusCode, serde_json::Value) {
        let res = local_router(state)
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/setlists")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), 65536).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }
    let (status, error) = list(mock_state()).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(error["code"], "database_unavailable");
    let (state, _dir) = mock_state_with_db();
    let conn = rusqlite::Connection::open(&state.session.db_path).unwrap();
    conn.execute("UPDATE setlists SET items_json='private-data'", [])
        .unwrap();
    let (status, error) = list(state.clone()).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(error["code"], "setlist_read_failed");
    assert!(error["request_id"].is_u64());
    assert!(!error.to_string().contains("private-data"));
    assert!(!error.to_string().contains(&state.session.db_path));
    conn.execute("DELETE FROM setlists", []).unwrap();
    assert_eq!(list(state).await, (StatusCode::OK, serde_json::json!([])));
}
