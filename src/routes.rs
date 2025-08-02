use std::sync::{Arc, Mutex};
use actix_web::{delete, get, post, web::{Data, Json}, HttpResponse, Responder};
use crate::{orderbook::Orderbook, types::{CreateOrder, CreateOrderLegacy, DeleteOrder}};

#[get("/depth")]
pub async fn get_depth(orderbook: Data<Arc<Mutex<Orderbook>>>) -> impl Responder {
    match orderbook.lock() {
        Ok(orderbook) => {
            let depth = orderbook.get_depth();
            HttpResponse::Ok().json(depth)
        }
        Err(_) => HttpResponse::InternalServerError().json("Failed to acquire lock"),
    }
}

#[post("/order")]
pub async fn create_order(
    orderbook: Data<Arc<Mutex<Orderbook>>>,
    order_json: Json<serde_json::Value>,
) -> impl Responder {
    // Try to parse as new format first, then fall back to legacy format
    let order = if let Ok(new_order) = serde_json::from_value::<CreateOrder>(order_json.clone()) {
        new_order
    } else if let Ok(legacy_order) = serde_json::from_value::<CreateOrderLegacy>(order_json.clone()) {
        legacy_order.into()
    } else {
        return HttpResponse::BadRequest().json("Invalid order format");
    };

    match orderbook.lock() {
        Ok(mut orderbook) => {
            let response = orderbook.create_order(order);
            HttpResponse::Ok().json(response)
        }
        Err(_) => HttpResponse::InternalServerError().json("Failed to acquire lock"),
    }
}

#[delete("/order")]
pub async fn delete_order(
    orderbook: Data<Arc<Mutex<Orderbook>>>,
    order: Json<DeleteOrder>,
) -> impl Responder {
    match orderbook.lock() {
        Ok(mut orderbook) => {
            let response = orderbook.delete_order(order.into_inner());
            HttpResponse::Ok().json(response)
        }
        Err(_) => HttpResponse::InternalServerError().json("Failed to acquire lock"),
    }
}

#[get("/trades")]
pub async fn get_recent_trades(_orderbook: Data<Arc<Mutex<Orderbook>>>) -> impl Responder {
    // Placeholder for trade history - would require additional storage
    HttpResponse::Ok().json(Vec::<String>::new())
}