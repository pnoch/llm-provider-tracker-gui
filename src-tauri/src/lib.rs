use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use std::sync::Mutex;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RateWindow {
    pub used_percent: f64,
    pub window_minutes: Option<i32>,
    pub resets_at: Option<String>,
    pub reset_description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProviderUsage {
    pub name: String,
    pub cli_name: String,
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

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CostBreakdown {
    pub provider: String,
    pub tokens: u64,
    pub cost_usd: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UsageResponse {
    pub providers: Vec<ProviderUsage>,
    pub costs: Vec<CostBreakdown>,
    pub total_cost_usd: f64,
    pub fetched_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AuthStatus {
    pub provider: String,
    pub authenticated: bool,
    pub account: Option<String>,
    pub needs_login: bool,
    pub login_url: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AppSettings {
    pub refresh_interval_seconds: u32,
    pub enabled_providers: Vec<String>,
    pub auto_refresh: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            refresh_interval_seconds: 60,
            enabled_providers: vec![
                "codex".to_string(),
                "claude".to_string(),
                "gemini".to_string(),
            ],
            auto_refresh: true,
        }
    }
}

struct AppState {
    settings: Mutex<AppSettings>,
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

fn get_providers_from_settings(settings: &AppSettings) -> Vec<caut::core::provider::Provider> {
    use caut::core::provider::Provider;
    
    let all_providers = Provider::ALL;
    
    if settings.enabled_providers.is_empty() || 
       settings.enabled_providers.iter().any(|p| p == "all") {
        return all_providers.to_vec();
    }
    
    all_providers
        .iter()
        .filter(|p| {
            let name = p.cli_name();
            settings.enabled_providers.iter().any(|e| e.to_lowercase() == name)
        })
        .copied()
        .collect()
}

fn parse_cost_provider_name(name: &str) -> Option<caut::core::provider::Provider> {
    use caut::core::provider::Provider;
    
    let lower = name.to_lowercase();
    for prov in Provider::ALL {
        if prov.cli_name() == lower {
            return Some(*prov);
        }
    }
    None
}

mod commands {
    use super::*;

    #[tauri::command]
    pub async fn get_usage(state: tauri::State<'_, AppState>) -> Result<UsageResponse, String> {
        let settings = state.settings.lock().unwrap().clone();
        let providers = get_providers_from_settings(&settings);

        let outcomes = caut::core::pipeline::fetch_providers_with_timeout(
            &providers,
            caut::core::fetch_plan::SourceMode::Auto,
            Some(std::time::Duration::from_secs(30)),
        )
        .await;

        let mut provider_usages = Vec::new();
        let mut costs = Vec::new();
        let mut total_cost = 0.0;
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
                cli_name: provider_name.clone(),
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
        }

        let costs_result = load_local_costs(&providers).await;
        if let Ok(cost_data) = costs_result {
            total_cost = cost_data.iter().map(|c| c.cost_usd).sum();
            costs = cost_data;
        }

        Ok(UsageResponse {
            providers: provider_usages,
            costs,
            total_cost_usd: total_cost,
            fetched_at: format_datetime(Some(fetched_at)).unwrap_or_default(),
        })
    }

    async fn load_local_costs(providers: &[caut::core::provider::Provider]) -> Result<Vec<CostBreakdown>, String> {
        let mut costs = Vec::new();
        
        for provider in providers {
            let provider_name = provider.cli_name().to_string();
            
            let cost = match provider {
                caut::core::provider::Provider::Codex => {
                    calculate_codex_cost().await.unwrap_or(0.0)
                }
                caut::core::provider::Provider::Claude => {
                    calculate_claude_cost().await.unwrap_or(0.0)
                }
                _ => 0.0,
            };
            
            costs.push(CostBreakdown {
                provider: provider_name,
                tokens: 0,
                cost_usd: cost,
            });
        }
        
        Ok(costs)
    }

    async fn calculate_codex_cost() -> Option<f64> {
        let cache_dir = dirs::cache_dir()?.join("caut");
        let cost_file = cache_dir.join("codex_cost.json");
        
        if cost_file.exists() {
            let content = std::fs::read_to_string(cost_file).ok()?;
            let data: serde_json::Value = serde_json::from_str(&content).ok()?;
            return data.get("total_cost").and_then(|v| v.as_f64());
        }
        
        let path = std::path::PathBuf::from("~/.caut/codex/cost.json");
        if path.exists() {
            let content = std::fs::read_to_string(path).ok()?;
            let data: serde_json::Value = serde_json::from_str(&content).ok()?;
            return data.get("total_cost").and_then(|v| v.as_f64());
        }
        
        None
    }

    async fn calculate_claude_cost() -> Option<f64> {
        let path = std::path::PathBuf::from("~/.caut/claude/cost.json");
        if path.exists() {
            let content = std::fs::read_to_string(path).ok()?;
            let data: serde_json::Value = serde_json::from_str(&content).ok()?;
            return data.get("total_cost").and_then(|v| v.as_f64());
        }
        None
    }

    #[tauri::command]
    pub async fn get_provider_details(provider: String) -> Result<ProviderUsage, String> {
        let prov = parse_cost_provider_name(&provider)
            .ok_or_else(|| format!("Unknown provider: {}", provider))?;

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
                    cli_name: prov.cli_name().to_string(),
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
                    cli_name: prov.cli_name().to_string(),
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
    pub fn get_settings(state: tauri::State<'_, AppState>) -> AppSettings {
        state.settings.lock().unwrap().clone()
    }

    #[tauri::command]
    pub fn save_settings(state: tauri::State<'_, AppState>, settings: AppSettings) -> Result<(), String> {
        let mut current = state.settings.lock().unwrap();
        *current = settings;
        
        if let Some(config_dir) = dirs::config_dir() {
            let config_path = config_dir.join("llm-provider-tracker-gui").join("settings.json");
            if let Some(parent) = config_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let json = serde_json::to_string_pretty(&*state.settings.lock().unwrap())
                .map_err(|e| e.to_string())?;
            let _ = std::fs::write(config_path, json);
        }
        
        Ok(())
    }

    #[tauri::command]
    pub fn get_all_providers() -> Vec<ProviderInfo> {
        use caut::core::provider::Provider;
        
        Provider::ALL.iter().map(|p| ProviderInfo {
            name: p.display_name().to_string(),
            cli_name: p.cli_name().to_string(),
            icon: get_provider_icon(*p),
        }).collect()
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

fn get_provider_icon(provider: caut::core::provider::Provider) -> String {
    match provider {
        caut::core::provider::Provider::Codex => "☄️".to_string(),
        caut::core::provider::Provider::Claude => "🧠".to_string(),
        caut::core::provider::Provider::Gemini => "✨".to_string(),
        caut::core::provider::Provider::Cursor => "💫".to_string(),
        caut::core::provider::Provider::Copilot => "🦾".to_string(),
        caut::core::provider::Provider::OpenCode => "🔓".to_string(),
        _ => "🤖".to_string(),
    }
}

#[derive(Debug, Serialize)]
pub struct ProviderInfo {
    pub name: String,
    pub cli_name: String,
    pub icon: String,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let settings = load_settings().unwrap_or_default();
    
    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::default()
                .level(log::LevelFilter::Info)
                .build(),
        )
        .manage(AppState {
            settings: Mutex::new(settings),
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_usage,
            commands::get_provider_details,
            commands::get_settings,
            commands::save_settings,
            commands::get_all_providers,
            commands::get_auth_status,
            commands::open_auth_url
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn load_settings() -> Option<AppSettings> {
    let config_path = dirs::config_dir()?
        .join("llm-provider-tracker-gui")
        .join("settings.json");
    
    if config_path.exists() {
        let content = std::fs::read_to_string(config_path).ok()?;
        serde_json::from_str(&content).ok()
    } else {
        None
    }
}
