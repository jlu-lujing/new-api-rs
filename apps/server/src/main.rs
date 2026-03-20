mod app;
mod bootstrap;
mod shutdown;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let app = app::build_application()?;
    bootstrap::initialize_application(&app).await?;
    let _background_workers = bootstrap::spawn_background_workers(&app);
    let router = bootstrap::build_router(&app);
    let addr = app.listen_addr()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;

    println!(
        "{} listening on http://{}",
        app.observability.service_name,
        listener.local_addr()?
    );

    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown::graceful_shutdown_signal())
        .await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::app;

    #[test]
    fn build_application_defaults_to_port_3000() {
        let application = app::build_application().unwrap();
        assert_eq!(application.config_store.startup.port, 3000);
    }

    #[test]
    fn application_listen_addr_uses_config_store() {
        let application = app::build_application().unwrap();
        assert_eq!(application.listen_addr().unwrap().port(), 3000);
    }
}
