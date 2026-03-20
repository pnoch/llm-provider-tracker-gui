use serde::Serialize;
use chrono::{DateTime, Utc};

#[derive(Debug, Serialize)]
pub struct RateWindow {
    pub used_percent: f64,
    pub window_minutes: Option<i32>,
    pub resets_at: Option<String>,
    pub reset_description: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ProviderUsage {
    pub name: String,
    pub model: String,
    pub account: Option<String>,
    pub primary_usage: Option<RateWindow>,
    pub secondary_usage: Option<RateWindow>,
    pub status: String,
    pub status_message: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct CostBreakdown {
    pub provider: String,
    pub tokens: u64,
    pub cost_usd: f64,
}

#[derive(Debug, Serialize)]
pub struct UsageResponse {
    pub providers: Vec<ProviderUsage>,
    pub costs: Vec<CostBreakdown>,
    pub total_cost_usd: f64,
    pub fetched_at: String,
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
                Err(_) => (
                    "Unknown".to_string(),
                    None,
                    None,
                    None,
                    format_datetime(Some(Utc::now())).unwrap_or_default(),
                ),
            };

            let usage = ProviderUsage {
                name: provider_display,
                model,
                account,
                primary_usage,
                secondary_usage,
                status,
                status_message,
                updated_at,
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
                })
            }
            Err(e) => Err(e.to_string()),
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
            commands::get_supported_providers
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
