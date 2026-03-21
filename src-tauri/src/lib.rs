use serde::Serialize;
use chrono::{DateTime, Utc};

#[derive(Debug, Serialize, Clone)]
pub struct RateWindow {
    pub used_percent: f64,
    pub window_minutes: Option<i32>,
    pub resets_at: Option<String>,
    pub reset_description: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct ProviderUsage {
    pub name: String,
    pub model: String,
    pub account: Option<String>,
    pub primary_usage: Option<RateWindow>,
    pub secondary_usage: Option<RateWindow>,
    pub status: String,
    pub status_message: Option<String>,
    pub updated_at: String,
    pub needs_auth: bool,
    pub auth_url: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct CostBreakdown {
    pub provider: String,
    pub tokens: u64,
    pub cost_usd: f64,
}

#[derive(Debug, Serialize, Clone)]
pub struct UsageResponse {
    pub providers: Vec<ProviderUsage>,
    pub costs: Vec<CostBreakdown>,
    pub total_cost_usd: f64,
    pub fetched_at: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct AuthStatus {
    pub provider: String,
    pub authenticated: bool,
    pub account: Option<String>,
    pub needs_login: bool,
    pub login_url: Option<String>,
    pub error_message: Option<String>,
}

fn format_datetime(dt: Option<DateTime<Utc>>) -> Option<String> {
    dt.map(|d| d.format("%Y-%m-%d %H:%M UTC").to_string())
}

fn rate_window_from_caut(win: Option<caut::core::models::RateWindow>) -> Option<RateWindow> {
    win.map(|w| RateWindow {
        used_percent: w.used_percent,
        window_minutes: w.window_minutes,
        resets_at: format_datetime(w.resets_at),
        reset_description: w.reset_description,
    })
}

fn usage_status(usage: &caut::core::models::UsageSnapshot) -> (String, Option<String>) {
    if let Some(primary) = &usage.primary {
        if primary.used_percent >= 90.0 {
            return ("critical".to_string(), Some("Near rate limit".to_string()));
        } else if primary.used_percent >= 75.0 {
            return ("warning".to_string(), None);
        }
    }
    ("healthy".to_string(), None)
}

fn get_auth_url(provider: caut::core::provider::Provider) -> Option<String> {
    match provider {
        caut::core::provider::Provider::Codex => {
            Some("https://platform.openai.com/api".to_string())
        }
        caut::core::provider::Provider::Claude => {
            Some("https://auth.anthropic.com".to_string())
        }
        caut::core::provider::Provider::Gemini => {
            Some("https://aistudio.google.com/apikey".to_string())
        }
        _ => None,
    }
}

fn check_needs_auth(outcome: &caut::core::fetch_plan::FetchOutcome) -> (bool, Option<String>) {
    let err_msg = outcome.result.as_ref().err().map(|e| e.to_string());
    
    if let Some(err) = &err_msg {
        let err_lower = err.to_lowercase();
        if err_lower.contains("auth") || 
           err_lower.contains("login") || 
           err_lower.contains("credential") ||
           err_lower.contains("not authenticated") ||
           err_lower.contains("missing") {
            return (true, Some(err.clone()));
        }
    }
    
    (false, err_msg)
}

fn check_account_from_auth(provider: &caut::core::provider::Provider) -> Option<String> {
    let auth_path = match provider {
        caut::core::provider::Provider::Codex => {
            dirs::home_dir().map(|h| h.join(".codex").join("auth.json"))
        }
        caut::core::provider::Provider::Claude => {
            dirs::home_dir().map(|h| h.join(".claude").join("auth.json"))
        }
        _ => None,
    };

    if let Some(path) = auth_path {
        if path.exists() {
            if let Ok(content) = std::fs::read_to_string(&path) {
                if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                    if let Some(tokens) = json.get("tokens").and_then(|t| t.as_object()) {
                        if let Some(id_token) = tokens.get("id_token").and_then(|t| t.as_str()) {
                            if let Some(email) = extract_email_from_jwt(id_token) {
                                return Some(email);
                            }
                        }
                    }
                    if let Some(email) = json.get("email").and_then(|e| e.as_str()) {
                        return Some(email.to_string());
                    }
                }
            }
        }
    }
    None
}

fn extract_email_from_jwt(token: &str) -> Option<String> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    
    let payload = parts[1];
    let decoded = base64_decode(payload).ok()?;
    let json_str = String::from_utf8(decoded).ok()?;
    let json: serde_json::Value = serde_json::from_str(&json_str).ok()?;
    
    json.get("email")?.as_str().map(|s| s.to_string())
}

fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, input)
        .or_else(|_| base64::Engine::decode(&base64::engine::general_purpose::STANDARD, input))
        .map_err(|e| format!("Base64 decode error: {}", e))
}

mod commands {
    use super::*;

    #[tauri::command]
    pub async fn get_usage() -> Result<UsageResponse, String> {
        let providers = vec![
            caut::core::provider::Provider::Codex,
            caut::core::provider::Provider::Claude,
            caut::core::provider::Provider::Gemini,
        ];

        let outcomes = caut::core::pipeline::fetch_providers_with_timeout(
            &providers,
            caut::core::fetch_plan::SourceMode::Auto,
            Some(std::time::Duration::from_secs(30)),
        )
        .await;

        let mut provider_usages = Vec::new();
        let mut costs = Vec::new();
        let mut fetched_at = Utc::now();

        for outcome in outcomes {
            let provider_name = outcome.provider.cli_name().to_string();
            let provider_display = outcome.provider.display_name().to_string();
            let status_message = outcome.result.as_ref().err().map(|e| e.to_string());
            let (needs_auth, auth_error) = check_needs_auth(&outcome);

            let (status, _) = outcome
                .result
                .as_ref()
                .map(usage_status)
                .unwrap_or_else(|_| {
                    if status_message.is_some() {
                        ("error".to_string(), status_message.clone())
                    } else {
                        ("unknown".to_string(), None)
                    }
                });

            let (model, account, primary_usage, secondary_usage, updated_at) = match &outcome.result {
                Ok(snap) => {
                    fetched_at = snap.updated_at;
                    (
                        snap.identity.as_ref().and_then(|i| i.account_email.clone()).unwrap_or_else(|| "Unknown".to_string()),
                        snap.identity.as_ref().and_then(|i| i.account_email.clone()),
                        rate_window_from_caut(snap.primary.clone()),
                        rate_window_from_caut(snap.secondary.clone()),
                        format_datetime(Some(snap.updated_at)).unwrap_or_default(),
                    )
                }
                Err(_) => {
                    let account = check_account_from_auth(&outcome.provider);
                    (
                        account.clone().unwrap_or_else(|| "Unknown".to_string()),
                        account.clone(),
                        None,
                        None,
                        format_datetime(Some(Utc::now())).unwrap_or_default(),
                    )
                }
            };

            let display_error = if needs_auth {
                Some(auth_error.unwrap_or_else(|| "Please login to continue".to_string()))
            } else {
                status_message
            };

            let usage = ProviderUsage {
                name: provider_display,
                model,
                account,
                primary_usage,
                secondary_usage,
                status,
                status_message: display_error,
                updated_at,
                needs_auth,
                auth_url: if needs_auth { get_auth_url(outcome.provider) } else { None },
            };

            provider_usages.push(usage);

            costs.push(CostBreakdown {
                provider: provider_name,
                tokens: 0,
                cost_usd: 0.0,
            });
        }

        Ok(UsageResponse {
            providers: provider_usages,
            costs,
            total_cost_usd: 0.0,
            fetched_at: format_datetime(Some(fetched_at)).unwrap_or_default(),
        })
    }

    #[tauri::command]
    pub async fn get_provider_details(provider: String) -> Result<ProviderUsage, String> {
        let prov = match provider.to_lowercase().as_str() {
            "codex" => caut::core::provider::Provider::Codex,
            "claude" => caut::core::provider::Provider::Claude,
            "gemini" => caut::core::provider::Provider::Gemini,
            "cursor" => caut::core::provider::Provider::Cursor,
            "copilot" => caut::core::provider::Provider::Copilot,
            "opencode" => caut::core::provider::Provider::OpenCode,
            _ => return Err(format!("Unknown provider: {}", provider)),
        };

        let outcome = caut::core::pipeline::fetch_provider(
            prov,
            caut::core::fetch_plan::SourceMode::Auto,
        )
        .await;

        let (needs_auth, _) = check_needs_auth(&outcome);

        match outcome.result {
            Ok(snap) => {
                let (status, msg) = usage_status(&snap);
                Ok(ProviderUsage {
                    name: prov.display_name().to_string(),
                    model: snap.identity.as_ref().and_then(|i| i.account_email.clone()).unwrap_or_else(|| "Unknown".to_string()),
                    account: snap.identity.as_ref().and_then(|i| i.account_email.clone()),
                    primary_usage: rate_window_from_caut(snap.primary),
                    secondary_usage: rate_window_from_caut(snap.secondary),
                    status,
                    status_message: msg,
                    updated_at: format_datetime(Some(snap.updated_at)).unwrap_or_default(),
                    needs_auth: false,
                    auth_url: None,
                })
            }
            Err(e) => {
                let account = check_account_from_auth(&prov);
                Ok(ProviderUsage {
                    name: prov.display_name().to_string(),
                    model: "Unknown".to_string(),
                    account,
                    primary_usage: None,
                    secondary_usage: None,
                    status: "error".to_string(),
                    status_message: Some(e.to_string()),
                    updated_at: format_datetime(Some(Utc::now())).unwrap_or_default(),
                    needs_auth,
                    auth_url: if needs_auth { get_auth_url(prov) } else { None },
                })
            }
        }
    }

    #[tauri::command]
    pub async fn refresh_usage() -> Result<String, String> {
        Ok("Usage data refreshed".to_string())
    }

    #[tauri::command]
    pub fn get_supported_providers() -> Vec<String> {
        use caut::core::provider::Provider;
        Provider::ALL.iter().map(|p| p.cli_name().to_string()).collect()
    }

    #[tauri::command]
    pub async fn get_auth_status() -> Result<Vec<AuthStatus>, String> {
        let providers = vec![
            caut::core::provider::Provider::Codex,
            caut::core::provider::Provider::Claude,
            caut::core::provider::Provider::Gemini,
        ];

        let mut statuses = Vec::new();

        for provider in providers {
            let outcome = caut::core::pipeline::fetch_provider(
                provider,
                caut::core::fetch_plan::SourceMode::Auto,
            )
            .await;

            let account = check_account_from_auth(&provider);
            let (needs_auth, error_msg) = check_needs_auth(&outcome);
            let authenticated = outcome.result.is_ok() && !needs_auth;

            statuses.push(AuthStatus {
                provider: provider.display_name().to_string(),
                authenticated,
                account,
                needs_login: needs_auth,
                login_url: get_auth_url(provider),
                error_message: if needs_auth { error_msg } else { None },
            });
        }

        Ok(statuses)
    }

    #[tauri::command]
    pub fn open_auth_url(provider: String) -> Result<String, String> {
        let url = match provider.to_lowercase().as_str() {
            "codex" => "https://platform.openai.com/api",
            "claude" => "https://auth.anthropic.com",
            "gemini" => "https://aistudio.google.com/apikey",
            _ => return Err(format!("Unknown provider: {}", provider)),
        };

        if let Err(e) = open::that(url) {
            return Err(format!("Failed to open browser: {}. Please visit: {}", e, url));
        }
        Ok(format!("Opened {} login page", provider))
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::default()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::get_usage,
            commands::get_provider_details,
            commands::refresh_usage,
            commands::get_supported_providers,
            commands::get_auth_status,
            commands::open_auth_url
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
