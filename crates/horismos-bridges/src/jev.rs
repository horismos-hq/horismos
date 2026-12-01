//! `JevBridge` (`bridges-jev` / `bridges-decisions` feature): TypeSafe's Jev,
//! a **text → decisions** model, over either OpenRouter's Decisions endpoint
//! or TypeSafe's own System One endpoint.
//!
//! Jev's wire protocol is the System One protocol, which other decision
//! models now speak too, so the client is [`DecisionsBridge`]; this module is
//! that bridge preset to Jev — the `jev` trace label, Jev's primitive limits,
//! and its fallback price — under the names the shipped API has always used.
//! Everything about the protocol, the schema mapping and the refusals is
//! documented on [`crate::decisions`].
//!
//! Spec: `docs/framework/08-bridge.md`

use async_trait::async_trait;
use horismos_core::bridge::{
    Bridge, BridgeError, NarrateRequest, NarrateResult, PerceiveRequest, PerceiveResult,
    RankRequest, RankResult,
};

pub use crate::decisions::PropertyHint;
use crate::decisions::{
    DecisionsBridge, DecisionsTransport, FallbackPrice, ModelLimits, OPENROUTER_KEY_ENV,
    OPENROUTER_URL, TYPESAFE_KEY_ENV, TYPESAFE_URL,
};

/// The **fallback** price for a Jev response that carries no `usage.cost`:
/// OpenRouter's observed list price for `typesafe/jev-1.13` on 2026-09-21,
/// prompt tokens at $0.042 per million with completion tokens billed at
/// zero. The wire normally reports the cost itself (measured 2026-09-21:
/// `"usage": {"input_tokens": 383, "output_tokens": 32, "cost": 1.6086e-05}`,
/// exactly 383 × 0.042 / 1e6) and that number is preferred — it is
/// per-transport-correct by construction and cannot go stale when a price
/// changes. Either way a trace's `cost_usd` is what doc 08 § Accounting calls
/// it, a "cost estimate", and `raw_metadata.price_basis` says which of the two
/// sources it came from.
pub(crate) const PROMPT_USD_PER_MTOK: f64 = 0.042;

/// The two gateways Jev is served on. Same request and response shape;
/// different URL, auth environment variable, and model alias.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JevTransport {
    /// `POST https://openrouter.ai/api/alpha/decisions`, `OPENROUTER_API_KEY`.
    OpenRouter,
    /// `POST https://api.typesafe.ai/v1/systemone`, `TYPESAFE_API_KEY`.
    TypeSafe,
}

impl JevTransport {
    /// The endpoint this transport posts to.
    pub fn url(self) -> &'static str {
        match self {
            JevTransport::OpenRouter => OPENROUTER_URL,
            JevTransport::TypeSafe => TYPESAFE_URL,
        }
    }

    /// The environment variable holding this transport's bearer token. A
    /// `_FILE`-suffixed variant names a file to read it from instead.
    pub fn key_env(self) -> &'static str {
        match self {
            JevTransport::OpenRouter => OPENROUTER_KEY_ENV,
            JevTransport::TypeSafe => TYPESAFE_KEY_ENV,
        }
    }

    /// The model alias this transport routes under.
    pub fn default_model(self) -> &'static str {
        match self {
            JevTransport::OpenRouter => "typesafe/jev-1.13",
            JevTransport::TypeSafe => "jev-1.13",
        }
    }

    /// Whether this transport's bearer token is configured at all: its
    /// environment variable, **or** the `_FILE` variant naming a file to
    /// read it from. [`JevBridge::from_env`] selects on this rather than on
    /// the bare variable, so a file-only deployment is not routed to a
    /// transport it never configured and then told at call time that some
    /// other variable is unset.
    pub fn key_configured(self) -> bool {
        DecisionsTransport::from(self).key_configured()
    }

    /// [`Self::key_configured`] against an injected environment, so the
    /// precedence is testable without mutating the process's own
    /// (`unsafe_code = "deny"` makes `std::env::set_var` a hard error).
    fn key_configured_in(self, lookup: impl Fn(&str) -> Option<String>) -> bool {
        DecisionsTransport::from(self).key_configured_in(lookup)
    }

    /// The `raw_metadata.price_basis` token for a response that carries no
    /// `usage.cost` of its own, so a cost-per-case can be grouped by where
    /// its number came from. [`PROMPT_USD_PER_MTOK`] is OpenRouter's
    /// observed price, so on the TypeSafe transport the fallback is a
    /// resale price rather than this transport's own, and says so in its
    /// own token; what that means is in the constant's documentation, not
    /// repeated into every trace.
    fn fallback_price_basis(self) -> &'static str {
        match self {
            JevTransport::OpenRouter => "openrouter-list-price-estimate",
            JevTransport::TypeSafe => "openrouter-list-price-estimate-on-typesafe-transport",
        }
    }
}

impl From<JevTransport> for DecisionsTransport {
    fn from(transport: JevTransport) -> Self {
        match transport {
            JevTransport::OpenRouter => DecisionsTransport::OpenRouter,
            JevTransport::TypeSafe => DecisionsTransport::TypeSafe,
        }
    }
}

/// Jev's limits: the reference `choice` and `score` primitives, no question
/// cap, and [`PROMPT_USD_PER_MTOK`] as the fallback price.
fn limits(transport: JevTransport) -> ModelLimits {
    ModelLimits {
        fallback_price: Some(FallbackPrice {
            usd_per_mtok: PROMPT_USD_PER_MTOK,
            basis: transport.fallback_price_basis().to_string(),
        }),
        ..ModelLimits::default()
    }
}

/// The Jev preset of [`DecisionsBridge`]: label `jev`, Jev's limits and
/// price, and refusal texts that name Jev.
pub(crate) fn preset(transport: JevTransport, model: impl Into<String>) -> DecisionsBridge {
    DecisionsBridge::new(transport.into(), "jev", model)
        .with_limits(limits(transport))
        .with_noun("Jev")
}

/// A `text → decisions` [`Bridge`] over TypeSafe's Jev: [`DecisionsBridge`]
/// preset to Jev.
pub struct JevBridge {
    inner: DecisionsBridge,
}

impl JevBridge {
    /// A bridge over `transport`, using that transport's default model alias.
    pub fn new(transport: JevTransport) -> Self {
        Self::with_model(transport, transport.default_model())
    }

    /// A bridge over `transport` pinned to a specific model id. Its trace id
    /// is `jev:{model}` and a response without `usage.cost` is charged at
    /// Jev's price whatever the model, so a model other than Jev belongs on a
    /// [`DecisionsBridge`] with its own label and limits instead.
    pub fn with_model(transport: JevTransport, model: impl Into<String>) -> Self {
        JevBridge {
            inner: preset(transport, model),
        }
    }

    /// Picks a transport from the environment: OpenRouter when its key is
    /// configured — `OPENROUTER_API_KEY`, or `OPENROUTER_API_KEY_FILE`
    /// naming a file to read it from — otherwise TypeSafe. `JEV_MODEL`
    /// overrides the chosen transport's default model alias.
    pub fn from_env() -> Self {
        Self::from_env_in(|name| std::env::var(name).ok())
    }

    /// [`Self::from_env`] against an injected environment, so the routing
    /// decision itself is testable without mutating the process's own
    /// (`unsafe_code = "deny"` makes `std::env::set_var` a hard error).
    fn from_env_in(lookup: impl Fn(&str) -> Option<String>) -> Self {
        let transport = if JevTransport::OpenRouter.key_configured_in(&lookup) {
            JevTransport::OpenRouter
        } else {
            JevTransport::TypeSafe
        };
        match lookup("JEV_MODEL") {
            Some(model) => Self::with_model(transport, model),
            None => Self::new(transport),
        }
    }

    /// Supplies the bearer token directly, in preference to the transport's
    /// environment variable — for a deployment that holds its secrets
    /// somewhere other than the process environment. Never logged, never
    /// placed in a trace.
    #[must_use]
    pub fn with_api_key(self, key: impl Into<String>) -> Self {
        JevBridge {
            inner: self.inner.with_api_key(key),
        }
    }

    /// Registers deployment-side wording/ordinality for the property whose
    /// local name is `property` (e.g. `"reducedMobility"`).
    #[must_use]
    pub fn with_hint(self, property: impl Into<String>, hint: PropertyHint) -> Self {
        JevBridge {
            inner: self.inner.with_hint(property, hint),
        }
    }

    /// Whether the OpenRouter transport asks for zero-data-retention routing;
    /// on by default. See [`DecisionsBridge::with_zdr`].
    #[must_use]
    pub fn with_zdr(self, zdr: bool) -> Self {
        JevBridge {
            inner: self.inner.with_zdr(zdr),
        }
    }
}

#[async_trait]
impl Bridge for JevBridge {
    async fn perceive(&self, req: PerceiveRequest) -> Result<PerceiveResult, BridgeError> {
        self.inner.perceive(req).await
    }

    async fn narrate(&self, req: NarrateRequest) -> Result<NarrateResult, BridgeError> {
        self.inner.narrate(req).await
    }

    async fn rank(&self, req: RankRequest) -> Result<RankResult, BridgeError> {
        self.inner.rank(req).await
    }

    /// The model **actually invoked**: `jev:` and the `model` the Decisions
    /// response reported (`typesafe/jev-1.13-20260917` for a call that
    /// requested the `typesafe/jev-1.13` alias), latched on the first
    /// successful call. Before any call — and after one that never returned
    /// a `model` — this is the configured alias.
    fn id(&self) -> &str {
        self.inner.id()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decisions::tests::vte_schema;

    #[test]
    fn a_file_only_key_still_configures_its_transport() {
        // A deployment holding its key in a gitignored file sets only the
        // `_FILE` variant; selecting on the bare variable would route it to
        // the other transport and then fail naming a variable it never set.
        let file_only = |name: &str| {
            (name == "OPENROUTER_API_KEY_FILE").then(|| "/run/secrets/openrouter".to_string())
        };
        assert!(JevTransport::OpenRouter.key_configured_in(file_only));
        assert!(
            !JevTransport::TypeSafe.key_configured_in(file_only),
            "nothing names a TypeSafe key"
        );
        assert!(
            JevTransport::TypeSafe
                .key_configured_in(|name| (name == "TYPESAFE_API_KEY").then(|| "k".to_string()))
        );
        assert!(!JevTransport::OpenRouter.key_configured_in(|_| None));
    }

    /// The transport `from_env` actually selects, driven through the same
    /// injected-environment seam: a key held only in a gitignored file must
    /// route to the transport that file names, not to the other one that
    /// would then fail naming a variable nobody set.
    #[test]
    fn from_env_routes_on_the_file_variant_too() {
        let file_only = |name: &str| {
            (name == "OPENROUTER_API_KEY_FILE").then(|| "/run/secrets/openrouter".to_string())
        };
        let bridge = JevBridge::from_env_in(file_only);
        assert_eq!(bridge.inner.endpoint(), JevTransport::OpenRouter.url());
        assert_eq!(bridge.id(), "jev:typesafe/jev-1.13");

        let typesafe_only = |name: &str| (name == "TYPESAFE_API_KEY").then(|| "k".to_string());
        let bridge = JevBridge::from_env_in(typesafe_only);
        assert_eq!(bridge.inner.endpoint(), JevTransport::TypeSafe.url());
        assert_eq!(bridge.id(), "jev:jev-1.13");

        let unconfigured = JevBridge::from_env_in(|_| None);
        assert_eq!(
            unconfigured.inner.endpoint(),
            JevTransport::TypeSafe.url(),
            "TypeSafe stays the default when nothing is configured"
        );

        let pinned = JevBridge::from_env_in(|name| match name {
            "OPENROUTER_API_KEY" => Some("k".to_string()),
            "JEV_MODEL" => Some("typesafe/jev-1.13-20260917".to_string()),
            _ => None,
        });
        assert_eq!(pinned.id(), "jev:typesafe/jev-1.13-20260917");
        assert_eq!(pinned.inner.endpoint(), JevTransport::OpenRouter.url());
    }

    #[test]
    fn id_is_the_configured_alias_before_any_call() {
        assert_eq!(
            JevBridge::new(JevTransport::OpenRouter).id(),
            "jev:typesafe/jev-1.13"
        );
        assert_eq!(
            JevBridge::new(JevTransport::TypeSafe).id(),
            "jev:jev-1.13",
            "the TypeSafe transport routes under the bare alias"
        );
    }

    /// Jev's refusals keep naming Jev: the preset is the shipped bridge, not
    /// a generic one wearing its label.
    #[tokio::test]
    async fn jev_s_refusals_still_name_jev() {
        let err = JevBridge::new(JevTransport::OpenRouter)
            .narrate(NarrateRequest {
                proof_text: ":recommendation := :PharmacologicProphylaxis".to_string(),
                audience: "charge-nurse".to_string(),
            })
            .await
            .expect_err("Jev has no text output channel");
        assert_eq!(
            err.domain_text(),
            "bridge jev:typesafe/jev-1.13 refused: Jev is a text→decisions model with no text \
             output channel, so it cannot render a proof into prose. Register a text-capable \
             bridge for the narration step; this bridge will not stitch prose out of answer keys."
        );
    }

    /// Run by hand against the live endpoint:
    /// `OPENROUTER_API_KEY=sk-or-... cargo test -p horismos-bridges --features
    /// bridges-jev -- --ignored live_perceive_smoke`.
    #[tokio::test]
    #[ignore = "needs a live OPENROUTER_API_KEY; not run in CI"]
    async fn live_perceive_smoke() {
        let bridge = JevBridge::from_env();
        let result = bridge
            .perceive(PerceiveRequest {
                text: "Bed-bound since admission. No previous clots. Not anticoagulated."
                    .to_string(),
                schema: vte_schema(),
            })
            .await
            .expect("live perceive should succeed with a real key");
        assert_eq!(result.instances.len(), 1);
        assert!(result.accounting.model.is_some());
    }
}
