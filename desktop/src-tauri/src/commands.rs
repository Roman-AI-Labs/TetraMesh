//! Tauri command wrappers for the TetraMesh desktop shell.
//!
//! The pure-Rust implementations live in `tetramesh_desktop::tauri_commands`
//! so they stay independently testable without the WebView toolchain. These
//! thin wrappers adapt them to Tauri's `State` extractor.

use tauri::State;

use tetramesh_desktop::tauri_commands::{
    boost_both_impl, connect_worker_impl, get_dashboard_state_impl, get_pairing_payload_impl,
    initialize_tetramesh_impl, pair_device_impl, reconnect_trusted_impl, revoke_device_impl,
    set_sharing_enabled_impl, submit_job_impl, DesktopState,
};

#[tauri::command]
pub async fn initialize_tetramesh(
    state: State<'_, DesktopState>,
    config: String,
) -> Result<String, String> {
    initialize_tetramesh_impl(state.inner(), &config).await
}

#[tauri::command]
pub async fn submit_job(
    state: State<'_, DesktopState>,
    job_json: String,
) -> Result<String, String> {
    submit_job_impl(state.inner(), &job_json).await
}

#[tauri::command]
pub async fn get_dashboard_state(state: State<'_, DesktopState>) -> Result<String, String> {
    get_dashboard_state_impl(state.inner()).await
}

#[tauri::command]
pub async fn cancel_job(
    state: State<'_, DesktopState>,
    job_id: String,
) -> Result<bool, String> {
    let app = state.inner().app().await.map_err(|e| e.to_string())?;
    app.cancel_job(&job_id).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_pairing_payload(
    state: State<'_, DesktopState>,
    address: Option<String>,
) -> Result<String, String> {
    get_pairing_payload_impl(state.inner(), address).await
}

#[tauri::command]
pub async fn pair_device(
    state: State<'_, DesktopState>,
    qr: String,
) -> Result<String, String> {
    pair_device_impl(state.inner(), &qr).await
}

#[tauri::command]
pub async fn connect_worker(
    state: State<'_, DesktopState>,
    address: String,
    device_id: String,
) -> Result<String, String> {
    connect_worker_impl(state.inner(), &address, &device_id).await
}

#[tauri::command]
pub async fn revoke_device(
    state: State<'_, DesktopState>,
    device_id: String,
) -> Result<bool, String> {
    revoke_device_impl(state.inner(), &device_id).await
}

#[tauri::command]
pub async fn set_sharing_enabled(
    state: State<'_, DesktopState>,
    enabled: bool,
) -> Result<String, String> {
    set_sharing_enabled_impl(state.inner(), enabled).await
}

#[tauri::command]
pub async fn boost_both(state: State<'_, DesktopState>) -> Result<String, String> {
    boost_both_impl(state.inner()).await
}

#[tauri::command]
pub async fn reconnect_trusted(state: State<'_, DesktopState>) -> Result<String, String> {
    reconnect_trusted_impl(state.inner()).await
}
