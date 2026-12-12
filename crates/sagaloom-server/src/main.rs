//! Self-hosted Sagaloom: the shared API plus the built web UI on one port.
//!
//! Environment (all optional):
//! - `PORT` (4321), `SAGALOOM_HOST` (0.0.0.0)
//! - `SAGALOOM_DATA` (./data): holds `books/` and `settings.json`
//! - `SAGALOOM_BOOKS`: books folder, overriding `$SAGALOOM_DATA/books`
//! - `SAGALOOM_WEB_DIR` (./dist): the built frontend
//! - `OLLAMA_HOST`: Ollama's address when settings leave it blank
//! - `SAGALOOM_PASSWORD` (+ `SAGALOOM_USER`, default "sagaloom"): require HTTP
//!   basic auth. Without it there is no login; set it before exposing the server
//!   beyond a network you trust.
//! - `SAGALOOM_ALLOWED_HOSTS`: the names the server answers to (comma
//!   separated), besides `localhost` and IP addresses, which it always does.
//!   Needed when it's reached by a domain name, behind a proxy that keeps it.
//!

use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use sagaloom_core::{AppState, Config, HostMode, api, env_var, setting};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

#[derive(Clone)]
struct Auth {
    expected: String,
}

async fn basic_auth(auth: axum::extract::State<Auth>, req: Request, next: Next) -> Response {
    let ok = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Basic "))
        .is_some_and(|got| constant_time_eq(got.trim().as_bytes(), auth.expected.as_bytes()));
    if ok {
        return next.run(req).await;
    }
    let mut res = (StatusCode::UNAUTHORIZED, Body::from("Authentication required")).into_response();
    res.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Basic realm=\"Sagaloom\", charset=\"UTF-8\""));
    res
}

/// The names the server answers to, besides localhost and IP addresses.
#[derive(Clone, Default)]
struct Hosts(Arc<Vec<String>>);

/// A `Host` (or an origin's host) without its port, lower case.
fn host_name(host: &str) -> String {
    let host = host.trim().to_ascii_lowercase();
    if let Some(rest) = host.strip_prefix('[') {
        return rest.split(']').next().unwrap_or("").to_string();
    }
    match host.rsplit_once(':') {
        Some((name, port)) if port.chars().all(|c| c.is_ascii_digit()) => name.to_string(),
        _ => host,
    }
}

/// A host and port as an origin gives them: lower case, without a default port.
fn authority(host: &str) -> String {
    let host = host.trim().to_ascii_lowercase();
    host.strip_suffix(":443").or_else(|| host.strip_suffix(":80")).map(str::to_string).unwrap_or(host)
}

/// A page that names this server by a name it doesn't know may be a stranger's
/// site that has pointed its own domain here (DNS rebinding). An IP address or
/// localhost can't be borrowed that way.
fn known_host(host: &str, hosts: &Hosts) -> bool {
    let name = host_name(host);
    name == "localhost" || name.ends_with(".localhost") || name.parse::<IpAddr>().is_ok() || hosts.0.contains(&name)
}

/// Turn away requests from pages on other sites. Reading is left alone (the
/// browser keeps another site from seeing the answer); a change must come
/// from the app's own page. `Origin` is the browser's word for where a
/// request comes from; behind a proxy, `Host` may be the proxy's view.
async fn same_site(axum::extract::State(hosts): axum::extract::State<Hosts>, req: Request, next: Next) -> Response {
    if let Err(error) = check_site(&req, &hosts) {
        return refuse(error);
    }
    next.run(req).await
}

fn check_site(req: &Request, hosts: &Hosts) -> Result<(), String> {
    let head = |name: &str| req.headers().get(name).and_then(|v| v.to_str().ok()).unwrap_or("");
    let host = head("host");
    if !known_host(host, hosts) {
        return Err(format!(
            "This server doesn't answer to “{}”. Add it to SAGALOOM_ALLOWED_HOSTS to reach it by that name.",
            host_name(host)
        ));
    }
    let reading = matches!(*req.method(), axum::http::Method::GET | axum::http::Method::HEAD | axum::http::Method::OPTIONS);
    let origin = head("origin");
    if !reading && !origin.is_empty() {
        let from = authority(origin.split_once("://").map_or("", |(_, rest)| rest));
        let ours = [host, head("x-forwarded-host")].iter().any(|h| !h.is_empty() && authority(h) == from);
        if !ours && !hosts.0.contains(&host_name(&from)) {
            return Err("Changes are only taken from Sagaloom's own page.".into());
        }
    }
    Ok(())
}

fn refuse(error: String) -> Response {
    (StatusCode::FORBIDDEN, axum::Json(serde_json::json!({ "error": error, "code": "forbidden" }))).into_response()
}

/// The built UI. Text files go out as the `.br` or `.gz` copy made at build
/// time (scripts/precompress.mjs) when the browser takes it, as is otherwise.
/// Files under `assets/` have a content hash in their name, so a browser
/// keeps them for a year; everything else, index.html above all, is checked
/// again on each load, so an upgrade shows at once.
fn web(dir: &Path) -> Router {
    // Unknown paths fall back to index.html so client-side routes reload fine.
    let index = ServeFile::new(dir.join("index.html")).precompressed_br().precompressed_gzip();
    let assets = Router::new()
        .fallback_service(ServeDir::new(dir.join("assets")).precompressed_br().precompressed_gzip())
        .layer(middleware::map_response(|res| cache_for(res, "public, max-age=31536000, immutable")));
    let rest = Router::new()
        .fallback_service(ServeDir::new(dir).precompressed_br().precompressed_gzip().fallback(index))
        .layer(middleware::map_response(|res| cache_for(res, "no-cache")));
    Router::new().nest("/assets", assets).fallback_service(rest)
}

/// Sets the cache policy on a found file; a 404 or error isn't cached.
async fn cache_for(mut res: Response, policy: &'static str) -> Response {
    if res.status().is_success() || res.status() == StatusCode::NOT_MODIFIED {
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(policy));
    }
    res
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,tower_http=warn".into()))
        .init();

    let config = Config::from_env("./data", HostMode::Server);
    let web_dir = PathBuf::from(setting("WEB_DIR").unwrap_or_else(|| "./dist".into()));
    let books_dir = config.books_dir.clone();
    let state = AppState::new(config);
    tokio::spawn(sagaloom_core::io::backup::keep(state.store.clone()));

    let mut app = api::router(state).fallback_service(web(&web_dir)).layer(TraceLayer::new_for_http());

    if let Some(password) = setting("PASSWORD") {
        let user = setting("USER").unwrap_or_else(|| "sagaloom".into());
        let expected = base64::engine::general_purpose::STANDARD.encode(format!("{user}:{password}"));
        app = app.layer(middleware::from_fn_with_state(Auth { expected }, basic_auth));
        tracing::info!("basic auth enabled for user {user}");
    }

    let hosts: Vec<String> = setting("ALLOWED_HOSTS").unwrap_or_default().split(',').map(host_name).filter(|h| !h.is_empty()).collect();
    // Outermost, so a stranger's page is turned away before anything else runs.
    app = app.layer(middleware::from_fn_with_state(Hosts(Arc::new(hosts)), same_site));

    let host = setting("HOST").unwrap_or_else(|| "0.0.0.0".into());
    let port: u16 = env_var("PORT").and_then(|p| p.parse().ok()).unwrap_or(4321);
    // Bind by name so `localhost`, `::1` and hostnames work; a typo fails
    // loudly instead of quietly falling back to every interface.
    let listener = tokio::net::TcpListener::bind((host.as_str(), port)).await.unwrap_or_else(|e| panic!("cannot bind {host}:{port}: {e}"));
    let addr = listener.local_addr().expect("local address");

    println!("\n  Sagaloom  ·  your local AI writing studio");
    println!("  ▸ http://{addr}");
    println!("  ▸ books: {}", books_dir.display());
    if !web_dir.join("index.html").exists() {
        println!("  ▸ no UI found in {} (API only)", web_dir.display());
    }
    println!();

    let (stop, stopping) = tokio::sync::watch::channel(false);
    let mut server = tokio::spawn(
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = stopping.clone().wait_for(|s| *s).await;
            })
            .into_future(),
    );
    tokio::select! {
        done = &mut server => {
            done.expect("server task").expect("server");
            return;
        }
        () = stop_signal() => {}
    }
    // New connections are refused at once. A request already running gets
    // a few seconds: a model's answer can stream for minutes, and books are
    // saved by rename, so cutting it off loses nothing on disk.
    tracing::info!("stopping");
    let _ = stop.send(true);
    if tokio::time::timeout(std::time::Duration::from_secs(5), server).await.is_err() {
        tracing::info!("stopped with requests still open");
    }
}

/// Ctrl+C, or SIGTERM from `docker stop`, systemd or Kubernetes. In a
/// container the server is PID 1, which the kernel never stops for a signal
/// it doesn't handle: without this, a stop would wait out its timeout.
async fn stop_signal() {
    let interrupt = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderMap;
    use tower::ServiceExt;

    async fn get(app: &Router, path: &str, accept: &str) -> (StatusCode, HeaderMap) {
        let req = Request::get(path).header(header::ACCEPT_ENCODING, accept).body(Body::empty()).unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        (res.status(), res.headers().clone())
    }

    fn built_ui() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("assets")).unwrap();
        for (name, body) in [
            ("index.html", "<p>Little Women</p>"),
            ("index.html.br", "br"),
            ("assets/index-abc.js", "console.log('Jo')"),
            ("assets/index-abc.js.br", "br"),
            ("assets/index-abc.js.gz", "gz"),
        ] {
            std::fs::write(dir.path().join(name), body).unwrap();
        }
        dir
    }

    async fn send(app: &Router, method: &str, headers: &[(&str, &str)]) -> StatusCode {
        let mut req = Request::builder().method(method).uri("/api/books");
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        app.clone().oneshot(req.body(Body::empty()).unwrap()).await.unwrap().status()
    }

    #[tokio::test]
    async fn only_its_own_page_may_change_things() {
        let hosts = Hosts(Arc::new(vec!["books.example.org".into()]));
        let app = Router::new()
            .route("/api/books", axum::routing::any(|| async { "ok" }))
            .layer(middleware::from_fn_with_state(hosts, same_site));
        let ok = StatusCode::OK;
        let no = StatusCode::FORBIDDEN;
        // By address or localhost, from its own page or with no page at all.
        assert_eq!(send(&app, "POST", &[("host", "127.0.0.1:4321"), ("origin", "http://127.0.0.1:4321")]).await, ok);
        assert_eq!(send(&app, "POST", &[("host", "[::1]:4321"), ("origin", "http://[::1]:4321")]).await, ok);
        assert_eq!(send(&app, "POST", &[("host", "localhost:4321")]).await, ok);
        assert_eq!(send(&app, "POST", &[("host", "books.example.org"), ("origin", "https://books.example.org")]).await, ok);
        // Behind a proxy that hands on its own address.
        let proxied = [("host", "10.0.0.5:4321"), ("x-forwarded-host", "books.example.org"), ("origin", "https://books.example.org")];
        assert_eq!(send(&app, "POST", &proxied).await, ok);
        // Another site's page may look, not change; another port is another site.
        assert_eq!(send(&app, "POST", &[("host", "127.0.0.1:4321"), ("origin", "http://127.0.0.1:8080")]).await, no);
        assert_eq!(send(&app, "POST", &[("host", "127.0.0.1:4321"), ("origin", "https://evil.example")]).await, no);
        assert_eq!(send(&app, "PUT", &[("host", "127.0.0.1:4321"), ("origin", "null")]).await, no);
        assert_eq!(send(&app, "GET", &[("host", "127.0.0.1:4321"), ("origin", "https://evil.example")]).await, ok);
        // A name it wasn't told about, as a rebinding page would use.
        assert_eq!(send(&app, "GET", &[("host", "rebind.evil.example:4321")]).await, no);
        assert_eq!(send(&app, "GET", &[]).await, no, "no Host at all");
    }

    #[tokio::test]
    async fn sends_the_compressed_copy_the_browser_takes() {
        let dir = built_ui();
        let app = web(dir.path());
        let encoding = |h: &HeaderMap| h.get(header::CONTENT_ENCODING).map(|v| v.to_str().unwrap().to_owned());
        assert_eq!(encoding(&get(&app, "/assets/index-abc.js", "gzip, br").await.1).as_deref(), Some("br"));
        assert_eq!(encoding(&get(&app, "/assets/index-abc.js", "gzip").await.1).as_deref(), Some("gzip"));
        assert_eq!(encoding(&get(&app, "/assets/index-abc.js", "identity").await.1), None);
    }

    #[tokio::test]
    async fn keeps_hashed_assets_and_checks_the_page_again() {
        let dir = built_ui();
        let app = web(dir.path());
        let cache = |h: &HeaderMap| h.get(header::CACHE_CONTROL).map(|v| v.to_str().unwrap().to_owned());

        let (status, headers) = get(&app, "/assets/index-abc.js", "br").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(cache(&headers).as_deref(), Some("public, max-age=31536000, immutable"));

        // A client-side route gets index.html, which must never be kept stale.
        for path in ["/", "/book/little-women/write"] {
            let (status, headers) = get(&app, path, "br").await;
            assert_eq!(status, StatusCode::OK, "{path}");
            assert_eq!(cache(&headers).as_deref(), Some("no-cache"), "{path}");
            assert_eq!(headers.get(header::CONTENT_ENCODING).unwrap(), "br", "{path}");
        }

        // A missing asset isn't cached for a year.
        let (status, headers) = get(&app, "/assets/gone.js", "br").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(cache(&headers), None);
    }
}
