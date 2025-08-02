use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use serde::{Deserialize, Serialize};
use crate::types::{CreateOrder, CreateOrderResponse, DeleteOrder, DeleteOrderResponse, Side, OrderType, Fill, OrderStatus};

#[derive(Clone, Debug)]
pub struct OpenOrder {
    pub price: f64,
    pub quantity: f64,
    pub side: Side,
    pub user_id: String,
    pub order_id: String,
    pub filled_quantity: f64,
    pub timestamp: u64,
}

pub struct Orderbook {
    pub bids: HashMap<String, Vec<OpenOrder>>,
    pub asks: HashMap<String, Vec<OpenOrder>>,
    pub order_id_index: u64,
    pub trade_id_index: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Depth {
    pub price: f64,
    pub quantity: f64,
}

#[derive(Serialize, Deserialize)]
pub struct DepthResponse {
    pub bids: Vec<Depth>,
    pub asks: Vec<Depth>,
}

impl Default for Orderbook {
    fn default() -> Self {
        Self {
            bids: HashMap::new(),
            asks: HashMap::new(),
            order_id_index: 0,
            trade_id_index: 0,
        }
    }
}

impl Orderbook {
    /// The heart of the matching engine - processes incoming orders
    pub fn create_order(&mut self, order: CreateOrder) -> CreateOrderResponse {
        let order_id = self.order_id_index.to_string();
        self.order_id_index += 1;
        
        let mut remaining_quantity = order.quantity;
        let mut fills = Vec::new();
        let mut total_filled_value = 0.0;
        let mut total_filled_quantity = 0.0;

        // STEP 1: Try to match the incoming order
        match order.side {
            Side::Buy => {
                // For buy orders, match against asks (sell orders)
                remaining_quantity = self.match_buy_order(
                    &order, 
                    &order_id, 
                    remaining_quantity, 
                    &mut fills, 
                    &mut total_filled_value, 
                    &mut total_filled_quantity
                );
            }
            Side::Sell => {
                // For sell orders, match against bids (buy orders)  
                remaining_quantity = self.match_sell_order(
                    &order, 
                    &order_id, 
                    remaining_quantity, 
                    &mut fills, 
                    &mut total_filled_value, 
                    &mut total_filled_quantity
                );
            }
        }

        // STEP 2: If there's remaining quantity and it's a limit order, add to book
        if remaining_quantity > 0.0 && order.order_type == OrderType::Limit {
            let open_order = OpenOrder {
                price: order.price,
                quantity: remaining_quantity,
                side: order.side.clone(),
                user_id: order.user_id,
                order_id: order_id.clone(),
                filled_quantity: total_filled_quantity,
                timestamp: SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64,
            };

            match order.side {
                Side::Buy => {
                    self.bids
                        .entry(order.price.to_string())
                        .or_insert_with(Vec::new)
                        .push(open_order);
                }
                Side::Sell => {
                    self.asks
                        .entry(order.price.to_string())
                        .or_insert_with(Vec::new)
                        .push(open_order);
                }
            }
        }

        // STEP 3: Determine order status and average price
        let status = if total_filled_quantity == 0.0 {
            OrderStatus::New
        } else if remaining_quantity > 0.0 {
            OrderStatus::PartiallyFilled
        } else {
            OrderStatus::Filled
        };

        let average_price = if total_filled_quantity > 0.0 {
            total_filled_value / total_filled_quantity
        } else {
            0.0
        };

        CreateOrderResponse {
            order_id,
            filled_quantity: total_filled_quantity,
            remaining_quantity,
            average_price,
            fills,
            status,
        }
    }

    /// Match incoming buy order against existing sell orders (asks)
    fn match_buy_order(
        &mut self,
        order: &CreateOrder,
        order_id: &str,
        mut remaining_quantity: f64,
        fills: &mut Vec<Fill>,
        total_filled_value: &mut f64,
        total_filled_quantity: &mut f64,
    ) -> f64 {
        // Get all ask prices and sort them (lowest first - best execution for buyer)
        let mut ask_prices: Vec<f64> = self.asks.keys()
            .filter_map(|price_str| price_str.parse().ok())
            .collect();
        ask_prices.sort_by(|a, b| a.partial_cmp(b).unwrap());

        for ask_price in ask_prices {
            // Check if buy order price is high enough to match this ask price
            let can_match = match order.order_type {
                OrderType::Market => true,  // Market orders match at any price
                OrderType::Limit => order.price >= ask_price,  // Limit orders only match if price is acceptable
            };

            if !can_match || remaining_quantity <= 0.0 {
                break;
            }

            let price_key = ask_price.to_string();
            if let Some(orders_at_price) = self.asks.get_mut(&price_key) {
                // Process orders at this price level (FIFO - first in, first out)
                let mut i = 0;
                while i < orders_at_price.len() && remaining_quantity > 0.0 {
                    let ask_order = &mut orders_at_price[i];
                    let available_quantity = ask_order.quantity - ask_order.filled_quantity;

                    if available_quantity > 0.0 {
                        // Calculate trade quantity (minimum of what's available and what's needed)
                        let trade_quantity = remaining_quantity.min(available_quantity);
                        let trade_price = ask_order.price;  // Price-time priority: use maker's price

                        // Execute the trade!
                        remaining_quantity -= trade_quantity;
                        ask_order.filled_quantity += trade_quantity;
                        *total_filled_quantity += trade_quantity;
                        *total_filled_value += trade_quantity * trade_price;

                        // Record the fill
                        fills.push(Fill {
                            trade_id: self.trade_id_index.to_string(),
                            quantity: trade_quantity,
                            price: trade_price,
                            maker_order_id: ask_order.order_id.clone(),
                            taker_order_id: order_id.to_string(),
                            timestamp: SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64,
                        });
                        self.trade_id_index += 1;

                        // If ask order is completely filled, remove it
                        if ask_order.filled_quantity >= ask_order.quantity {
                            orders_at_price.remove(i);
                        } else {
                            i += 1;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
        }

        // Clean up empty price levels
        self.asks.retain(|_, orders| !orders.is_empty());
        remaining_quantity
    }

    /// Match incoming sell order against existing buy orders (bids)
    fn match_sell_order(
        &mut self,
        order: &CreateOrder,
        order_id: &str,
        mut remaining_quantity: f64,
        fills: &mut Vec<Fill>,
        total_filled_value: &mut f64,
        total_filled_quantity: &mut f64,
    ) -> f64 {
        // Get all bid prices and sort them (highest first - best execution for seller)
        let mut bid_prices: Vec<f64> = self.bids.keys()
            .filter_map(|price_str| price_str.parse().ok())
            .collect();
        bid_prices.sort_by(|a, b| b.partial_cmp(a).unwrap());  // Descending order

        for bid_price in bid_prices {
            // Check if sell order price is low enough to match this bid price
            let can_match = match order.order_type {
                OrderType::Market => true,  // Market orders match at any price
                OrderType::Limit => order.price <= bid_price,  // Limit orders only match if price is acceptable
            };

            if !can_match || remaining_quantity <= 0.0 {
                break;
            }

            let price_key = bid_price.to_string();
            if let Some(orders_at_price) = self.bids.get_mut(&price_key) {
                // Process orders at this price level (FIFO)
                let mut i = 0;
                while i < orders_at_price.len() && remaining_quantity > 0.0 {
                    let bid_order = &mut orders_at_price[i];
                    let available_quantity = bid_order.quantity - bid_order.filled_quantity;

                    if available_quantity > 0.0 {
                        // Calculate trade quantity
                        let trade_quantity = remaining_quantity.min(available_quantity);
                        let trade_price = bid_order.price;  // Use maker's price

                        // Execute the trade!
                        remaining_quantity -= trade_quantity;
                        bid_order.filled_quantity += trade_quantity;
                        *total_filled_quantity += trade_quantity;
                        *total_filled_value += trade_quantity * trade_price;

                        // Record the fill
                        fills.push(Fill {
                            trade_id: self.trade_id_index.to_string(),
                            quantity: trade_quantity,
                            price: trade_price,
                            maker_order_id: bid_order.order_id.clone(),
                            taker_order_id: order_id.to_string(),
                            timestamp: SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64,
                        });
                        self.trade_id_index += 1;

                        // If bid order is completely filled, remove it
                        if bid_order.filled_quantity >= bid_order.quantity {
                            orders_at_price.remove(i);
                        } else {
                            i += 1;
                        }
                    } else {
                        i += 1;
                    }
                }
            }
        }

        // Clean up empty price levels
        self.bids.retain(|_, orders| !orders.is_empty());
        remaining_quantity
    }

    pub fn delete_order(&mut self, order: DeleteOrder) -> DeleteOrderResponse {
        let mut found_order: Option<OpenOrder> = None;

        // Search in bids
        for (price, orders) in self.bids.iter_mut() {
            if let Some(pos) = orders.iter().position(|o| o.order_id == order.order_id && o.user_id == order.user_id) {
                found_order = Some(orders.remove(pos));
                break;
            }
        }

        // If not found in bids, search in asks
        if found_order.is_none() {
            for (price, orders) in self.asks.iter_mut() {
                if let Some(pos) = orders.iter().position(|o| o.order_id == order.order_id && o.user_id == order.user_id) {
                    found_order = Some(orders.remove(pos));
                    break;
                }
            }
        }

        // Clean up empty price levels
        self.bids.retain(|_, orders| !orders.is_empty());
        self.asks.retain(|_, orders| !orders.is_empty());

        match found_order {
            Some(order) => DeleteOrderResponse {
                success: true,
                remaining_quantity: order.quantity - order.filled_quantity,
                filled_quantity: order.filled_quantity,
                average_price: if order.filled_quantity > 0.0 { order.price } else { 0.0 },
            },
            None => DeleteOrderResponse {
                success: false,
                remaining_quantity: 0.0,
                filled_quantity: 0.0,
                average_price: 0.0,
            },
        }
    }

    pub fn get_depth(&self) -> DepthResponse {
        let mut bids: Vec<Depth> = self.bids
            .iter()
            .map(|(price, orders)| Depth {
                price: price.parse().unwrap_or(0.0),
                quantity: orders.iter().map(|o| o.quantity - o.filled_quantity).sum(),
            })
            .filter(|depth| depth.quantity > 0.0)
            .collect();

        let mut asks: Vec<Depth> = self.asks
            .iter()
            .map(|(price, orders)| Depth {
                price: price.parse().unwrap_or(0.0),
                quantity: orders.iter().map(|o| o.quantity - o.filled_quantity).sum(),
            })
            .filter(|depth| depth.quantity > 0.0)
            .collect();

        // Sort bids by price descending (highest first)
        bids.sort_by(|a, b| b.price.partial_cmp(&a.price).unwrap());
        
        // Sort asks by price ascending (lowest first)
        asks.sort_by(|a, b| a.price.partial_cmp(&b.price).unwrap());

        DepthResponse { bids, asks }
    }
}