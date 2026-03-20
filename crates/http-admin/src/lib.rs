use axum::Router;
mod routes;

pub fn router() -> Router {
    routes::router()
}
