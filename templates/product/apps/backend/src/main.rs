use axum::{Json, Router, routing::get};
use serde::Serialize;
use utoipa::{OpenApi, ToSchema};

const PRODUCT: &str = "__PRODUCT__";

#[derive(Serialize, ToSchema)]
struct Health {
    product: &'static str,
    ok: bool,
}

#[utoipa::path(get, path = "/api/health", responses((status = 200, body = Health)))]
async fn health() -> Json<Health> {
    Json(Health {
        product: PRODUCT,
        ok: true,
    })
}

#[derive(OpenApi)]
#[openapi(paths(health), components(schemas(Health)))]
struct Api;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--openapi") {
        println!("{}", Api::openapi().to_pretty_json().unwrap());
        return Ok(());
    }
    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/openapi.json", get(|| async { Json(Api::openapi()) }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3100").await?;
    axum::serve(listener, app).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn health_contract() {
        let Json(status) = health().await;
        assert!(status.ok);
        assert_eq!(status.product, PRODUCT);
        let schema = Api::openapi().to_pretty_json().unwrap();
        assert_eq!(schema, include_str!("../../../openapi.json").trim());
    }
}
