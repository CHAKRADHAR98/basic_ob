use std::sync::{Arc, Mutex};
use actix_web::{web::{self, Data}, App, HttpServer};

pub mod routes;
pub mod types;
pub mod orderbook;

use crate::orderbook::Orderbook;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let orderbook = Arc::new(Mutex::new(Orderbook::default()));

    HttpServer::new(move || {
        App::new()
            .app_data(Data::new(orderbook.clone()))
            .service(routes::create_order)
            .service(routes::delete_order)
            .service(routes::get_depth)
            .service(routes::get_recent_trades)
    })
    .bind("127.0.0.1:8080")?
    .run()
    .await
}