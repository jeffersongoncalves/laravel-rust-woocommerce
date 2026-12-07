![Laravel Rust WooCommerce](banners/laravel-rust-woocommerce.png)

# Laravel Rust WooCommerce

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-woocommerce?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-woocommerce/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-woocommerce/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-woocommerce/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-woocommerce?style=flat-square)](LICENSE.md)

[WooCommerce](https://woocommerce.com/) REST API v3 client for [Laravel for Rust](https://laravel.com/rust): products, variations, categories, tags, orders, order notes, refunds, customers, coupons, webhooks, taxes, payment gateways, shipping zones, reports, system status and batch writes.

Rust port of [jeffersongoncalves/laravel-woocommerce](https://github.com/jeffersongoncalves/laravel-woocommerce). The PHP package's ~60 `listX/getX/createX/updateX/deleteX` methods become one `Resource` per collection; calls return the decoded JSON and failures are `Err` with WooCommerce's status, `code` and `message`.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-woocommerce = { git = "https://github.com/jeffersongoncalves/laravel-rust-woocommerce" }
```

```rust
providers.add(laravel_rust_woocommerce::WoocommerceServiceProvider);
```

| Env | Default | |
|---|---|---|
| `WOOCOMMERCE_BASE_URL` | empty | Store URL, e.g. `https://shop.example.com` |
| `WOOCOMMERCE_CONSUMER_KEY` | empty | `ck_...` |
| `WOOCOMMERCE_CONSUMER_SECRET` | empty | `cs_...` |
| `WOOCOMMERCE_NAMESPACE` | `wp-json/wc/v3` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_woocommerce::Woocommerce;
use serde_json::json;

async fn shop(woo: Inject<Woocommerce>) -> laravel::Result<()> {
    let processing = woo.orders().list(&[("status", "processing"), ("per_page", "50")]).await?;
    woo.orders().update(123, json!({ "status": "completed" })).await?;
    woo.add_order_note(123, "Shipped via DHL", true).await?;
    woo.variations(45).update(67, json!({ "stock_quantity": 10 })).await?;
    woo.batch("products", json!({ "update": [{ "id": 45, "featured": true }] })).await?;
    Ok(())
}
```

Collections: `products()`, `variations(product)`, `product_categories()`, `product_tags()`, `orders()`, `order_notes(order)`, `refunds(order)`, `customers()`, `coupons()`, `webhooks()`, `taxes()`, `payment_gateways()`, `shipping_zones()`. Each has `list(filters)`, `get(id)`, `create(attrs)`, `update(id, attrs)` and `delete(id, force)`.

| Shortcuts | |
|---|---|
| `add_order_note(order, note, customer_note)`, `delete_customer(id, reassign)`, `create_webhook(topic, url, attrs)` | |
| `shipping_zone_methods(zone)`, `sales_report(filters)`, `top_sellers_report(filters)`, `system_status()` | |
| `batch(resource, {"create", "update", "delete"})` | |

`get/post/put/delete` reach any other endpoint under the namespace.

## Errors

`Result<Value, WoocommerceError>`: `Api { status, code, message, body }`, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
