mod addons;
mod api;
mod config;
mod media;
mod net;
mod store;
mod torbox;

#[cfg(test)]
mod tests;

use anyhow::{Context, Result, bail};
use std::{
    env,
    io::{self, Read},
    net::SocketAddr,
    path::PathBuf,
};
use tokio::net::TcpListener;
use zeroize::Zeroizing;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "watch_server=info".into()),
        )
        .init();
    let mut args = env::args_os().skip(1);
    let path = match args.next().as_deref().and_then(|arg| arg.to_str()) {
        Some("--help" | "-h") => {
            println!(
                "watch-server [--config FILE]\nwatch-server hash-password   # reads the password from stdin\nwatch-server new-key         # generates a random Stremio installation key"
            );
            return Ok(());
        }
        Some("--version" | "-V") => {
            println!("watch-server {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Some("hash-password") => {
            let mut input = Zeroizing::new(String::new());
            io::stdin().take(1024).read_to_string(&mut input)?;
            let password = input.trim_end_matches(['\r', '\n']);
            if !(8..=256).contains(&password.len()) || password.contains(['\r', '\n', '\0']) {
                bail!("provide one password of 8 to 256 bytes on stdin");
            }
            println!("{}", config::hash_password(password)?);
            return Ok(());
        }
        Some("new-key") => {
            println!("{}", config::new_key());
            return Ok(());
        }
        Some("--config") => args
            .next()
            .map(PathBuf::from)
            .context("missing config path")?,
        None => env::var_os("WATCH_CONFIG")
            .map(PathBuf::from)
            .unwrap_or_else(|| "watch.toml".into()),
        _ => bail!("unknown command; see watch-server --help"),
    };
    if args.next().is_some() {
        bail!("unexpected argument; see watch-server --help");
    }
    let cfg = config::Config::load(&path)?;
    let listen = cfg.listen;
    let listener = TcpListener::bind(listen)
        .await
        .context("could not bind listen address")?;
    let state = api::App::new(cfg)?;
    tracing::info!(address = %listener.local_addr()?, "watch server listening");
    axum::serve(
        listener,
        api::router(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown())
    .await?;
    Ok(())
}

async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! { _ = term.recv() => (), _ = tokio::signal::ctrl_c() => () }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
