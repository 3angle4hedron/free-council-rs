//! Curated catalog of free-tier LLM API providers, verified 2026-12-18.
//!
//! Only providers with a real free path are listed. Providers whose free tiers had
//! ended by that date (GitHub Models, Mistral, Hugging Face router credits, Together,
//! DeepInfra, OpenCode Zen) are deliberately absent.

use crate::envfile;
use crate::state::ModelInfo;
use serde::{Deserialize, Serialize};
use std::env;

/// A provider as shown on the page and used to build seats.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub signup_url: String,
    pub keys_url: String,
    pub base_url: String,
    pub env_var: String,
    pub alt_envs: Vec<String>,
    pub extra_envs: Vec<String>,
    pub needs_key: bool,
    pub free_notes: String,
    pub signup_steps: Vec<String>,
    pub models: Vec<String>,
}

struct Def {
    id: &'static str,
    name: &'static str,
    signup_url: &'static str,
    keys_url: &'static str,
    base_url: &'static str,
    env_var: &'static str,
    alt_envs: &'static [&'static str],
    extra_envs: &'static [&'static str],
    needs_key: bool,
    free_notes: &'static str,
    signup_steps: &'static [&'static str],
    models: &'static [&'static str],
}

const DEFS: &[Def] = &[
    Def {
        id: "openrouter",
        name: "OpenRouter",
        signup_url: "https://openrouter.ai/sign-up",
        keys_url: "https://openrouter.ai/settings/keys",
        base_url: "https://openrouter.ai/api/v1",
        env_var: "OPENROUTER_API_KEY",
        alt_envs: &[],
        extra_envs: &[],
        needs_key: true,
        free_notes: "Free models carry the ':free' suffix. 20 requests/min; 50/day on accounts under $10 in credits, 1000/day with $10+ (checked 2026-12-18).",
        signup_steps: &[
            "Create a free OpenRouter account.",
            "Open Settings -> Keys and create a key.",
            "Paste it here with the form below.",
        ],
        models: &[],
    },
    Def {
        id: "google-ai-studio",
        name: "Google AI Studio (Gemini API)",
        signup_url: "https://aistudio.google.com/apikey",
        keys_url: "https://aistudio.google.com/apikey",
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai/",
        env_var: "GOOGLE_API_KEY",
        alt_envs: &["GEMINI_API_KEY"],
        extra_envs: &[],
        needs_key: true,
        free_notes: "Free tier API key from AI Studio; per-model rate limits; free-tier prompts may be used to improve Google products. A key whose prepayment credits are depleted returns HTTP 402.",
        signup_steps: &[
            "Sign in at AI Studio with a Google account.",
            "Click 'Create API key' and copy it.",
            "Paste it here; it is saved as GOOGLE_API_KEY (GEMINI_API_KEY also works).",
        ],
        models: &[
            "gemini-4-hydrogen",
            "gemini-3.8-flash",
            "gemini-3.6-flash",
            "gemini-3.5-flash-lite",
            "gemma-4-31b-it",
            "gemma-4-26b-a4b-it",
        ],
    },
    Def {
        id: "groq",
        name: "Groq",
        signup_url: "https://console.groq.com/",
        keys_url: "https://console.groq.com/keys",
        base_url: "https://api.groq.com/openai/v1",
        env_var: "GROQ_API_KEY",
        alt_envs: &[],
        extra_envs: &[],
        needs_key: true,
        free_notes: "Free tier: 10 requests/min, 100 requests/day (2026-12-18).",
        signup_steps: &[
            "Sign up at console.groq.com with email or GitHub.",
            "Open API Keys and create a key.",
            "Paste it here.",
        ],
        models: &["openai/gpt-oss-120b", "openai/gpt-oss-20b", "qwen/qwen3.8-27b"],
    },
    Def {
        id: "nvidia-nim",
        name: "NVIDIA NIM (build.nvidia.com)",
        signup_url: "https://build.nvidia.com/",
        keys_url: "https://build.nvidia.com/settings/api-keys",
        base_url: "https://integrate.api.nvidia.com/v1",
        env_var: "NVIDIA_API_KEY",
        alt_envs: &[],
        extra_envs: &[],
        needs_key: true,
        free_notes: "Free prototyping on build.nvidia.com; around 40 requests/min reported; no card (2026-12-18).",
        signup_steps: &[
            "Create a free NVIDIA build.nvidia.com account.",
            "Open Settings -> API Keys and generate a key.",
            "Paste it here.",
        ],
        models: &[
            "moonshotai/kimi-k3.1-pro",
            "nvidia/nemotron-3-ultra-550b-a55b",
            "qwen/qwen4-35b-a3b",
            "z-ai/glm-5.3-flash",
        ],
    },
    Def {
        id: "cloudflare-workers-ai",
        name: "Cloudflare Workers AI",
        signup_url: "https://dash.cloudflare.com/sign-up",
        keys_url: "https://dash.cloudflare.com/profile/api-tokens",
        base_url: "https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/v1",
        env_var: "CLOUDFLARE_API_TOKEN",
        alt_envs: &[],
        extra_envs: &["CLOUDFLARE_ACCOUNT_ID"],
        needs_key: true,
        free_notes: "Free plan: 10,000 Neurons/day. Needs CLOUDFLARE_ACCOUNT_ID as well as the token; the base URL fills in the account id from that variable.",
        signup_steps: &[
            "Sign up for Cloudflare and open Workers AI.",
            "Copy your Account ID and set CLOUDFLARE_ACCOUNT_ID in ~/.hermes/.env.",
            "Create an API token with Workers AI access and paste the token here.",
        ],
        models: &["@cf/openai/gpt-oss-120b", "@cf/qwen/qwen3.8-27b"],
    },
    Def {
        id: "sambanova",
        name: "SambaNova Cloud",
        signup_url: "https://cloud.sambanova.ai/",
        keys_url: "https://cloud.sambanova.ai/apis",
        base_url: "https://api.sambanova.ai/v1",
        env_var: "SAMBANOVA_API_KEY",
        alt_envs: &[],
        extra_envs: &[],
        needs_key: true,
        free_notes: "Free tier: 20 requests/min, 20 requests/day (2026-12-18).",
        signup_steps: &[
            "Create a free SambaNova Cloud account.",
            "Open API Keys and generate a key.",
            "Paste it here.",
        ],
        models: &["gpt-oss-120b", "gemma-4-31B-it"],
    },
    Def {
        id: "zai",
        name: "Z.ai (GLM)",
        signup_url: "https://z.ai/",
        keys_url: "https://z.ai/manage-apikey/apikey-list",
        base_url: "https://api.z.ai/api/paas/v4",
        env_var: "GLM_API_KEY",
        alt_envs: &[],
        extra_envs: &[],
        needs_key: true,
        free_notes: "Free GLM flash models; rate limited (2026-12-18).",
        signup_steps: &[
            "Sign up at z.ai.",
            "Open API Keys and create a key.",
            "Paste it here.",
        ],
        models: &["glm-4.7-flash", "glm-4.5-flash", "glm-4.6v-flash"],
    },
    Def {
        id: "requesty",
        name: "Requesty Router",
        signup_url: "https://app.requesty.ai/",
        keys_url: "https://app.requesty.ai/",
        base_url: "https://router.requesty.ai/v1",
        env_var: "REQUESTY_API_KEY",
        alt_envs: &[],
        extra_envs: &[],
        needs_key: true,
        free_notes: "Free tier: 200 requests/day (2026-12-18). API keys are in the dashboard.",
        signup_steps: &[
            "Create a free Requesty account.",
            "Copy an API key from the dashboard.",
            "Paste it here.",
        ],
        models: &["google/gemma-4-31b-it", "nvidia/nemotron-3-ultra-550b-a55b"],
    },
    Def {
        id: "vercel-ai-gateway",
        name: "Vercel AI Gateway",
        signup_url: "https://vercel.com/signup",
        keys_url: "https://vercel.com/dashboard/ai-gateway",
        base_url: "https://ai-gateway.vercel.sh/v1",
        env_var: "AI_GATEWAY_API_KEY",
        alt_envs: &[],
        extra_envs: &[],
        needs_key: true,
        free_notes: "$5/month credit on the free plan, card required; 8 models priced at $0 (2026-12-19, read from GET /v1/models).",
        signup_steps: &[
            "Create a Vercel account (card required for the free credit).",
            "Open AI Gateway and create an API key.",
            "Paste it here.",
        ],
        models: &[
            "nvidia/nemotron-3.5-lightning-free",
            "recursive/flint-v1.1",
            "reflection/beam-contributor",
            "scaledown/toolcall",
            "stealth/glyph-cluster",
            "subquadratic/subq-savant-1.4",
        ],
    },
    Def {
        id: "ovhcloud-ai-endpoints",
        name: "OVHcloud AI Endpoints (keyless)",
        signup_url: "https://www.ovhcloud.com/en/public-cloud/ai-endpoints/",
        keys_url: "https://www.ovhcloud.com/en/public-cloud/ai-endpoints/",
        base_url: "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1",
        env_var: "OVHCLOUD_API_KEY",
        alt_envs: &[],
        extra_envs: &[],
        needs_key: false,
        free_notes: "Keyless public endpoints: about 2 requests/min, no account or API key needed (2026-12-18).",
        signup_steps: &[
            "Nothing to sign up for: the public endpoint needs no key.",
            "Keep usage polite: about 2 requests/min.",
            "Pick any model id from the list below.",
        ],
        models: &[
            "DeepSeek-V4.1-Flash-1017",
            "Qwen3.5-397B-A17B",
            "Qwen3.8-27B",
            "gpt-oss-120b",
            "Meta-Llama-3_3-70B-Instruct",
            "Qwen3.6-27B",
            "gemma-4-26b-a4b",
            "Qwen3.5-9B",
            "gpt-oss-20b",
        ],
    },
    Def {
        id: "cohere",
        name: "Cohere",
        signup_url: "https://dashboard.cohere.com/",
        keys_url: "https://dashboard.cohere.com/api-keys",
        base_url: "https://api.cohere.ai/compatibility/v1",
        env_var: "COHERE_API_KEY",
        alt_envs: &[],
        extra_envs: &[],
        needs_key: true,
        free_notes: "Trial key: 1,000 calls/month, 20 requests/min (2026-12-18). Compatibility endpoint is OpenAI-compatible (2026-12-19: chat ids read from GET /v1/models).",
        signup_steps: &[
            "Create a free Cohere dashboard account.",
            "Open API Keys and copy the trial key.",
            "Paste it here.",
        ],
        models: &[
            "command-a-plus-05-2026",
            "command-a-03-2025",
            "command-a-reasoning-08-2025",
            "command-a-translate-08-2025",
            "command-a-vision-07-2025",
            "command-r-plus-08-2024",
            "command-r-08-2024",
            "command-r7b-12-2024",
        ],
    },
    Def {
        id: "scaleway",
        name: "Scaleway Generative APIs",
        signup_url: "https://console.scaleway.com/",
        keys_url: "https://console.scaleway.com/iam/api-keys",
        base_url: "https://api.scaleway.ai/v1",
        env_var: "SCALEWAY_API_KEY",
        alt_envs: &[],
        extra_envs: &[],
        needs_key: true,
        free_notes: "One-time 1M free tokens on signup, not recurring (2026-12-18). Chat ids read from GET /v1/models (2026-12-19).",
        signup_steps: &[
            "Create a Scaleway account and open Generative APIs.",
            "Generate an API key under IAM -> API keys.",
            "Paste it here.",
        ],
        models: &[
            "qwen3.8-27b",
            "gpt-oss-120b",
            "llama-3.3-70b-instruct",
            "mistral-medium-3.5-128b",
            "glm-5.3",
            "deepseek-v4.1-flash-1214",
        ],
    },
    Def {
        id: "cerebras",
        name: "Cerebras",
        signup_url: "https://cloud.cerebras.ai/",
        keys_url: "https://cloud.cerebras.ai/",
        base_url: "https://api.cerebras.ai/v1",
        env_var: "CEREBRAS_API_KEY",
        alt_envs: &[],
        extra_envs: &[],
        needs_key: true,
        free_notes: "One-time $5 trial credit, not recurring (2026-12-18). Very fast inference. Model ids read from GET /v1/models (2026-12-19).",
        signup_steps: &[
            "Create a free Cerebras Cloud account.",
            "Open API Keys and create a key.",
            "Paste it here.",
        ],
        models: &["gpt-oss-120b", "qwen-3.8-27b", "inkling-2-small"],
    },
];

/// Unauthenticated model lists worth checking for daily discovery.
pub const DISCOVERY_SOURCES: &[(&str, &str)] = &[
    ("OpenRouter", "https://openrouter.ai/api/v1/models"),
    ("models.dev", "https://models.dev/api.json"),
    ("providers.dev", "https://providers.dev/api/v3/meta"),
    ("Requesty", "https://router.requesty.ai/v1/models"),
    ("OVHcloud AI Endpoints", "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1/models"),
];

/// The curated providers, with OpenRouter's model list filled from the last refresh.
pub fn providers(live_openrouter: &[ModelInfo]) -> Vec<Provider> {
    DEFS.iter()
        .map(|d| {
            let models: Vec<String> = if d.id == "openrouter" {
                live_openrouter.iter().map(|m| m.id.clone()).collect()
            } else {
                d.models.iter().map(|m| m.to_string()).collect()
            };
            Provider {
                id: d.id.to_string(),
                name: d.name.to_string(),
                signup_url: d.signup_url.to_string(),
                keys_url: d.keys_url.to_string(),
                base_url: d.base_url.to_string(),
                env_var: d.env_var.to_string(),
                alt_envs: d.alt_envs.iter().map(|s| s.to_string()).collect(),
                extra_envs: d.extra_envs.iter().map(|s| s.to_string()).collect(),
                needs_key: d.needs_key,
                free_notes: d.free_notes.to_string(),
                signup_steps: d.signup_steps.iter().map(|s| s.to_string()).collect(),
                models,
            }
        })
        .collect()
}

/// Base URL with test/proxy override and `{account_id}` substitution applied.
///
/// `FREE_COUNCIL_BASE_URL_<PROVIDER_ID>` (uppercase, `-` -> `_`) overrides the catalog
/// base URL, which lets tests point seats at a local mock server.
pub fn base_url_for(p: &Provider) -> String {
    let env_key = format!("FREE_COUNCIL_BASE_URL_{}", p.id.to_uppercase().replace('-', "_"));
    let mut url = env::var(env_key).unwrap_or_else(|_| p.base_url.clone());
    if url.contains("{account_id}") {
        if let Some(hit) = envfile::lookup_var("CLOUDFLARE_ACCOUNT_ID") {
            url = url.replace("{account_id}", &hit.value);
        }
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envfile::valid_env_name;

    #[test]
    fn catalog_is_consistent() {
        let live = vec![ModelInfo { id: "liquid/lfm-3-1.7b:free".into(), name: "LFM".into(), context_length: 1 }];
        let list = providers(&live);
        assert_eq!(list.len(), DEFS.len());
        let mut ids: Vec<&str> = list.iter().map(|p| p.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), list.len(), "provider ids must be unique");
        for p in &list {
            assert!(valid_env_name(&p.env_var), "bad env var for {}", p.id);
            assert!(p.signup_url.starts_with("https://"), "{} signup url", p.id);
            assert!(p.keys_url.starts_with("https://"), "{} keys url", p.id);
            assert!(p.base_url.starts_with("https://"), "{} base url", p.id);
            assert!(!p.free_notes.is_empty(), "{} notes", p.id);
            assert!(!p.signup_steps.is_empty(), "{} steps", p.id);
            assert!(valid_env_name(&p.env_var));
        }
        assert!(list.iter().any(|p| p.id == "openrouter"));
        let openrouter = list.iter().find(|p| p.id == "openrouter").unwrap();
        assert_eq!(openrouter.models, vec!["liquid/lfm-3-1.7b:free".to_string()]);
    }

    #[test]
    fn excluded_providers_are_not_listed() {
        let list = providers(&[]);
        for bad in ["github-models", "mistral", "huggingface", "together", "deepinfra", "opencode-zen"] {
            assert!(!list.iter().any(|p| p.id == bad), "{bad} has no free tier and must not be listed");
        }
    }

    #[test]
    fn ovhcloud_is_keyless_with_models() {
        let list = providers(&[]);
        let p = list.iter().find(|p| p.id == "ovhcloud-ai-endpoints").unwrap();
        assert!(!p.needs_key);
        assert!(!p.models.is_empty());
        assert!(p.models.iter().any(|m| m == "DeepSeek-V4.1-Flash-1017"));
    }
}
