mod admin_service;
mod audit;
mod channel_db;
mod db_queries;
mod db_support;
mod log_db;
mod model_db;
mod option_db;
mod repository;
mod state;
mod subscription_db;
mod subscription_order_db;
mod token_db;
mod topup_db;
mod user_db;
mod vendor_db;
use axum::Router;
mod routes;
pub use state::AdminRuntimeSync;
pub use state::AdminState;

pub fn router() -> Router {
    router_with_state(AdminState::default())
}

pub fn router_with_state(state: AdminState) -> Router {
    routes::router(state)
}
