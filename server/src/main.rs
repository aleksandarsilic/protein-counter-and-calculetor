//! Server entrypoint.

use protein_server::app::{assert_config, build_app, AppState};
use protein_server::config::load_settings;
use protein_server::logging::configure_logging;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A real environment variable always wins; a stray .env never overwrites it.
    let _ = dotenvy::dotenv();

    let settings = load_settings();
    configure_logging(if settings.env == "test" {
        "WARNING"
    } else {
        "INFO"
    });

    let addr = format!("{}:{}", settings.host, settings.port);
    let state = AppState::new(settings).await?;
    assert_config(&state.settings)?;

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    let local = listener.local_addr()?;
    tracing::info!(
        target: "protein.entry",
        "listening on http://{local} (db={})",
        state.database_target()
    );

    axum::serve(
        listener,
        build_app(state).into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;
    Ok(())
}
