use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_woocommerce::{Woocommerce, WoocommerceConfig, WoocommerceError};
use serde_json::{Value, json};

fn woo() -> Woocommerce {
    Woocommerce::new(WoocommerceConfig {
        base_url: "https://shop.test/".into(),
        consumer_key: "ck".into(),
        consumer_secret: "cs".into(),
        ..WoocommerceConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn calls_the_api() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "id": 1 }));
            let woo = woo();
            woo.orders()
                .list(&[("status", "processing"), ("per_page", "50")])
                .await?;
            woo.variations(12)
                .update(34, json!({ "regular_price": "9.90" }))
                .await?;
            woo.products().delete(12, false).await?;
            woo.delete_customer(7, Some(1)).await?;
            woo.add_order_note(99, "Shipped", true).await?;
            woo.batch("/products/", json!({ "delete": [1, 2] })).await?;
            woo.payment_gateways().get("bacs").await?;

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://shop.test/wp-json/wc/v3/orders?status=processing&per_page=50"
            );
            assert_eq!(sent[0].header("authorization"), Some("Basic Y2s6Y3M="));
            assert_eq!(sent[1].method(), "PUT");
            assert_eq!(
                sent[1].url(),
                "https://shop.test/wp-json/wc/v3/products/12/variations/34"
            );
            assert_eq!(
                sent[2].url(),
                "https://shop.test/wp-json/wc/v3/products/12?force=false"
            );
            assert_eq!(
                sent[3].url(),
                "https://shop.test/wp-json/wc/v3/customers/7?force=true&reassign=1"
            );
            assert_eq!(
                sent[4].json::<Value>().unwrap(),
                json!({ "note": "Shipped", "customer_note": true })
            );
            assert_eq!(
                sent[5].url(),
                "https://shop.test/wp-json/wc/v3/products/batch"
            );
            assert_eq!(
                sent[6].url(),
                "https://shop.test/wp-json/wc/v3/payment_gateways/bacs"
            );
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn reports_errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(404)
                    .json(json!({ "code": "woocommerce_rest_product_invalid_id", "message": "Invalid ID.", "data": { "status": 404 } })),
            );
            match woo().products().get(1).await {
                Err(WoocommerceError::Api { status, code, message, .. }) => {
                    assert_eq!(
                        (status, code.as_deref(), message.as_str()),
                        (404, Some("woocommerce_rest_product_invalid_id"), "Invalid ID.")
                    );
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
