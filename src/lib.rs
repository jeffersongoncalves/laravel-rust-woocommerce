//! WooCommerce REST API v3 client for Laravel for Rust: products, variations, categories, tags,
//! orders, order notes, refunds, customers, coupons, webhooks, taxes, payment gateways,
//! shipping zones, reports, system status and batch writes.

use std::fmt::{self, Display};

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Map, Value, json};

/// Package config, read from `WOOCOMMERCE_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WoocommerceConfig {
    /// Store URL, `WOOCOMMERCE_BASE_URL` (`https://shop.example.com`).
    pub base_url: String,
    /// `WOOCOMMERCE_CONSUMER_KEY` (`ck_...`), the basic-auth user.
    pub consumer_key: String,
    /// `WOOCOMMERCE_CONSUMER_SECRET` (`cs_...`), the basic-auth password.
    pub consumer_secret: String,
    /// `WOOCOMMERCE_NAMESPACE`, default `wp-json/wc/v3`.
    pub namespace: String,
}

impl Default for WoocommerceConfig {
    fn default() -> Self {
        Self {
            base_url: String::new(),
            consumer_key: String::new(),
            consumer_secret: String::new(),
            namespace: "wp-json/wc/v3".into(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum WoocommerceError {
    /// WooCommerce refused the call: its `message` (and `code`, like
    /// `woocommerce_rest_product_invalid_id`), the HTTP status and the whole body.
    Api {
        status: u16,
        code: Option<String>,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for WoocommerceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "WooCommerce request failed: {error}"),
        }
    }
}

impl std::error::Error for WoocommerceError {}

pub type Result<T> = std::result::Result<T, WoocommerceError>;

/// Query filters (`per_page`, `page`, `status`, `search`, `after`, ...).
pub type Filters<'a> = &'a [(&'a str, &'a str)];

/// WooCommerce REST API client.
#[derive(Debug, Clone, Default)]
pub struct Woocommerce {
    config: WoocommerceConfig,
}

#[allow(clippy::missing_errors_doc)]
impl Woocommerce {
    #[must_use]
    pub fn new(config: WoocommerceConfig) -> Self {
        Self { config }
    }

    async fn send(&self, request: impl FnOnce(PendingRequest) -> PendingRequest) -> Result<Value> {
        let base = format!(
            "{}/{}",
            self.config.base_url.trim_end_matches('/'),
            self.config.namespace.trim_matches('/')
        );
        let pending = PendingRequest::new()
            .base_url(base)
            .basic_auth(&self.config.consumer_key, &self.config.consumer_secret)
            .accept_json();
        let response = request(pending)
            .send()
            .await
            .map_err(WoocommerceError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let code = body["code"].as_str().map(str::to_owned);
            let message = body["message"].as_str().map_or_else(
                || format!("WooCommerce API error (HTTP {status})."),
                str::to_owned,
            );
            return Err(WoocommerceError::Api {
                status,
                code,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, filters: Filters<'_>) -> Result<Value> {
        let query: Vec<_> = filters.to_vec();
        self.send(|r| r.get(path).query(query)).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.post(path).json(body)).await
    }

    pub async fn put(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.put(path).json(body)).await
    }

    pub async fn delete(&self, path: &str, params: Filters<'_>) -> Result<Value> {
        let query: Vec<_> = params.to_vec();
        self.send(|r| r.delete(path).query(query)).await
    }

    fn resource(&self, path: impl Into<String>) -> Resource<'_> {
        Resource {
            client: self,
            path: path.into(),
        }
    }

    #[must_use]
    pub fn products(&self) -> Resource<'_> {
        self.resource("/products")
    }

    #[must_use]
    pub fn variations(&self, product_id: u64) -> Resource<'_> {
        self.resource(format!("/products/{product_id}/variations"))
    }

    #[must_use]
    pub fn product_categories(&self) -> Resource<'_> {
        self.resource("/products/categories")
    }

    #[must_use]
    pub fn product_tags(&self) -> Resource<'_> {
        self.resource("/products/tags")
    }

    #[must_use]
    pub fn orders(&self) -> Resource<'_> {
        self.resource("/orders")
    }

    #[must_use]
    pub fn order_notes(&self, order_id: u64) -> Resource<'_> {
        self.resource(format!("/orders/{order_id}/notes"))
    }

    #[must_use]
    pub fn refunds(&self, order_id: u64) -> Resource<'_> {
        self.resource(format!("/orders/{order_id}/refunds"))
    }

    #[must_use]
    pub fn customers(&self) -> Resource<'_> {
        self.resource("/customers")
    }

    #[must_use]
    pub fn coupons(&self) -> Resource<'_> {
        self.resource("/coupons")
    }

    #[must_use]
    pub fn webhooks(&self) -> Resource<'_> {
        self.resource("/webhooks")
    }

    #[must_use]
    pub fn taxes(&self) -> Resource<'_> {
        self.resource("/taxes")
    }

    /// `get`/`update` by gateway id (`bacs`, `stripe`, ...).
    #[must_use]
    pub fn payment_gateways(&self) -> Resource<'_> {
        self.resource("/payment_gateways")
    }

    #[must_use]
    pub fn shipping_zones(&self) -> Resource<'_> {
        self.resource("/shipping/zones")
    }

    pub async fn add_order_note(
        &self,
        order_id: u64,
        note: &str,
        customer_note: bool,
    ) -> Result<Value> {
        self.order_notes(order_id)
            .create(json!({ "note": note, "customer_note": customer_note }))
            .await
    }

    /// Deletes a customer, giving their posts to `reassign`.
    pub async fn delete_customer(&self, id: u64, reassign: Option<u64>) -> Result<Value> {
        let reassign = reassign.map(|r| r.to_string());
        let mut params = vec![("force", "true")];
        params.extend(reassign.as_deref().map(|r| ("reassign", r)));
        self.delete(&format!("/customers/{id}"), &params).await
    }

    /// `topic`: `order.created`, `product.updated`, ...; `attributes`: `name`, `secret`, `status`.
    pub async fn create_webhook(
        &self,
        topic: &str,
        delivery_url: &str,
        attributes: Value,
    ) -> Result<Value> {
        let mut body = match attributes {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        body.insert("topic".into(), json!(topic));
        body.insert("delivery_url".into(), json!(delivery_url));
        self.webhooks().create(Value::Object(body)).await
    }

    pub async fn shipping_zone_methods(&self, zone_id: u64) -> Result<Value> {
        self.get(&format!("/shipping/zones/{zone_id}/methods"), &[])
            .await
    }

    /// `period` (`week`, `month`, `last_month`, `year`) or `date_min`/`date_max`.
    pub async fn sales_report(&self, filters: Filters<'_>) -> Result<Value> {
        self.get("/reports/sales", filters).await
    }

    pub async fn top_sellers_report(&self, filters: Filters<'_>) -> Result<Value> {
        self.get("/reports/top_sellers", filters).await
    }

    pub async fn system_status(&self) -> Result<Value> {
        self.get("/system_status", &[]).await
    }

    /// `POST <resource>/batch` with `{"create": [...], "update": [...], "delete": [ids]}`;
    /// `resource` like `products` or `products/12/variations`.
    pub async fn batch(&self, resource: &str, payload: Value) -> Result<Value> {
        self.post(&format!("/{}/batch", resource.trim_matches('/')), payload)
            .await
    }
}

/// One collection (`/products`, `/orders/12/notes`, ...).
pub struct Resource<'a> {
    client: &'a Woocommerce,
    path: String,
}

#[allow(clippy::missing_errors_doc)]
impl Resource<'_> {
    pub async fn list(&self, filters: Filters<'_>) -> Result<Value> {
        self.client.get(&self.path, filters).await
    }

    pub async fn get(&self, id: impl Display) -> Result<Value> {
        self.client.get(&format!("{}/{id}", self.path), &[]).await
    }

    pub async fn create(&self, attributes: Value) -> Result<Value> {
        self.client.post(&self.path, attributes).await
    }

    pub async fn update(&self, id: impl Display, attributes: Value) -> Result<Value> {
        self.client
            .put(&format!("{}/{id}", self.path), attributes)
            .await
    }

    /// `force`: delete for good instead of moving to the trash (required by categories, tags,
    /// notes, refunds, webhooks, taxes, customers).
    pub async fn delete(&self, id: impl Display, force: bool) -> Result<Value> {
        let force = if force { "true" } else { "false" };
        self.client
            .delete(&format!("{}/{id}", self.path), &[("force", force)])
            .await
    }
}

/// Reads `WOOCOMMERCE_*` and registers a shared [`Woocommerce`] (`Inject<Woocommerce>`).
pub struct WoocommerceServiceProvider;

impl ServiceProvider for WoocommerceServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = WoocommerceConfig::default();
        config.set(WoocommerceConfig {
            base_url: env.get("WOOCOMMERCE_BASE_URL").unwrap_or_default(),
            consumer_key: env.get("WOOCOMMERCE_CONSUMER_KEY").unwrap_or_default(),
            consumer_secret: env.get("WOOCOMMERCE_CONSUMER_SECRET").unwrap_or_default(),
            namespace: env
                .get::<String>("WOOCOMMERCE_NAMESPACE")
                .filter(|v| !v.is_empty())
                .unwrap_or(defaults.namespace),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<WoocommerceConfig>().clone();
        app.instance(Woocommerce::new(config));
    }
}
