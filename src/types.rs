use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateOrder {
    pub price: f64,
    pub quantity: f64,
    pub user_id: String,
    pub side: Side,
    pub order_type: OrderType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum OrderType {
    Limit,   // Order with specific price
    Market,  // Execute immediately at best available price
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DeleteOrder {
    pub order_id: String,
    pub user_id: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateOrderResponse {
    pub order_id: String,
    pub filled_quantity: f64,
    pub remaining_quantity: f64,
    pub average_price: f64,
    pub fills: Vec<Fill>,
    pub status: OrderStatus,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DeleteOrderResponse {
    pub success: bool,
    pub remaining_quantity: f64,
    pub filled_quantity: f64,
    pub average_price: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fill {
    pub trade_id: String,
    pub quantity: f64,
    pub price: f64,
    pub maker_order_id: String,
    pub taker_order_id: String,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OrderStatus {
    New,
    PartiallyFilled,
    Filled,
    Cancelled,
}

// Backward compatibility for old API format
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateOrderLegacy {
    pub price: f64,
    pub quantity: f64,
    pub user_id: String,
    pub side: Side,
}

impl From<CreateOrderLegacy> for CreateOrder {
    fn from(legacy: CreateOrderLegacy) -> Self {
        CreateOrder {
            price: legacy.price,
            quantity: legacy.quantity,
            user_id: legacy.user_id,
            side: legacy.side,
            order_type: OrderType::Limit,
        }
    }
}
