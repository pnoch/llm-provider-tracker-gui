import { useState, useEffect, useCallback, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";

interface RateWindow {
  used_percent: number;
  window_minutes: number | null;
  resets_at: string | null;
  reset_description: string | null;
}

interface ProviderUsage {
  name: string;
  cli_name: string;
  model: string;
  account: string | null;
  primary_usage: RateWindow | null;
  secondary_usage: RateWindow | null;
  status: string;
  status_message: string | null;
  updated_at: string;
  needs_auth: boolean;
  auth_url: string | null;
}

interface CostBreakdown {
  provider: string;
  tokens: number;
  cost_usd: number;
}

interface UsageResponse {
  providers: ProviderUsage[];
  costs: CostBreakdown[];
  total_cost_usd: number;
  fetched_at: string;
}

interface ProviderInfo {
  name: string;
  cli_name: string;
  icon: string;
}

interface AppSettings {
  refresh_interval_seconds: number;
  enabled_providers: string[];
  auto_refresh: boolean;
}

type Tab = "usage" | "costs" | "settings";

const PROVIDER_ICONS: Record<string, string> = {
  Codex: "☄️",
  Claude: "🧠",
  Gemini: "✨",
  Cursor: "💫",
  Copilot: "🦾",
  OpenCode: "🔓",
  default: "🤖",
};

function App() {
  const [usage, setUsage] = useState<UsageResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [isRefreshing, setIsRefreshing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selectedProvider, setSelectedProvider] = useState<ProviderUsage | null>(null);
  const [lastRefresh, setLastRefresh] = useState<Date | null>(null);
  const [loggingIn, setLoggingIn] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<Tab>("usage");
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [allProviders, setAllProviders] = useState<ProviderInfo[]>([]);
  const refreshIntervalRef = useRef<number | null>(null);

  const loadUsage = useCallback(async (isManual = false) => {
    if (isManual) {
      setIsRefreshing(true);
    } else {
      setLoading(true);
    }
    setError(null);
    try {
      const result = await invoke<UsageResponse>("get_usage");
      setUsage(result);
      setLastRefresh(new Date());
      if (selectedProvider) {
        const updated = result.providers.find(p => p.cli_name === selectedProvider.cli_name);
        if (updated) setSelectedProvider(updated);
      }
    } catch (err) {
      setError(getFriendlyError(String(err)));
    } finally {
      setLoading(false);
      setIsRefreshing(false);
    }
  }, [selectedProvider]);

  const loadSettings = useCallback(async () => {
    try {
      const s = await invoke<AppSettings>("get_settings");
      setSettings(s);
    } catch (err) {
      console.error("Failed to load settings:", err);
      setSettings({
        refresh_interval_seconds: 60,
        enabled_providers: ["codex", "claude", "gemini"],
        auto_refresh: true,
      });
    }
  }, []);

  const loadAllProviders = useCallback(async () => {
    try {
      const providers = await invoke<ProviderInfo[]>("get_all_providers");
      setAllProviders(providers);
    } catch (err) {
      console.error("Failed to load providers:", err);
    }
  }, []);

  useEffect(() => {
    loadUsage();
    loadSettings();
    loadAllProviders();
  }, [loadUsage, loadSettings, loadAllProviders]);

  useEffect(() => {
    if (settings?.auto_refresh && settings?.refresh_interval_seconds > 0) {
      refreshIntervalRef.current = window.setInterval(() => {
        loadUsage(false);
      }, settings.refresh_interval_seconds * 1000);
    }

    return () => {
      if (refreshIntervalRef.current) {
        clearInterval(refreshIntervalRef.current);
      }
    };
  }, [settings?.auto_refresh, settings?.refresh_interval_seconds, loadUsage]);

  async function handleLogin(provider: string) {
    setLoggingIn(provider);
    try {
      await invoke("open_auth_url", { provider });
    } catch (err) {
      console.error("Login error:", err);
    } finally {
      setLoggingIn(null);
    }
  }

  async function saveSettings(newSettings: AppSettings) {
    try {
      await invoke("save_settings", { settings: newSettings });
      setSettings(newSettings);
    } catch (err) {
      console.error("Failed to save settings:", err);
    }
  }

  function toggleProvider(providerCliName: string) {
    if (!settings) return;
    
    const current = [...settings.enabled_providers];
    const idx = current.indexOf(providerCliName);
    
    if (idx >= 0) {
      current.splice(idx, 1);
    } else {
      current.push(providerCliName);
    }
    
    saveSettings({ ...settings, enabled_providers: current });
  }

  function getFriendlyError(err: string): string {
    if (err.includes("network") || err.includes("Connection")) {
      return "Unable to connect. Check your internet connection.";
    }
    if (err.includes("timeout")) {
      return "Request timed out. Please try again.";
    }
    if (err.includes("auth") || err.includes("login")) {
      return "Authentication required. Please check your credentials.";
    }
    return "Something went wrong. Please try again.";
  }

  function getStatusColor(status: string): string {
    switch (status) {
      case "healthy": return "#22c55e";
      case "warning": return "#f59e0b";
      case "critical": return "#ef4444";
      case "error": return "#ef4444";
      default: return "#94a3b8";
    }
  }

  function getStatusLabel(status: string): string {
    switch (status) {
      case "healthy": return "Healthy";
      case "warning": return "Warning";
      case "critical": return "Critical";
      case "error": return "Error";
      default: return "Unknown";
    }
  }

  function getUsageBar(percent: number): { width: string; color: string } {
    let color = "#22c55e";
    if (percent >= 90) color = "#ef4444";
    else if (percent >= 75) color = "#f59e0b";
    else if (percent >= 50) color = "#3b82f6";
    return { width: `${Math.min(percent, 100)}%`, color };
  }

  function getProviderIcon(name: string): string {
    return PROVIDER_ICONS[name] || PROVIDER_ICONS.default;
  }

  function formatTime(date: Date | null): string {
    if (!date) return "";
    return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  }

  function formatCurrency(amount: number): string {
    return new Intl.NumberFormat("en-US", {
      style: "currency",
      currency: "USD",
      minimumFractionDigits: 4,
      maximumFractionDigits: 4,
    }).format(amount);
  }

  function getCostForProvider(providerCliName: string): CostBreakdown | undefined {
    return usage?.costs.find(c => c.provider === providerCliName);
  }

  if (selectedProvider) {
    const cost = getCostForProvider(selectedProvider.cli_name);
    
    return (
      <div className="app">
        <header className="header">
          <div className="header-title">
            <button className="back-button" onClick={() => setSelectedProvider(null)}>
              ← Back
            </button>
          </div>
          <div className="header-actions">
            <button onClick={() => loadUsage(true)} disabled={isRefreshing} className="refresh-btn">
              {isRefreshing ? "⟳" : "↻"} Refresh
            </button>
          </div>
        </header>

        <main className="content">
          <div className="detail-view">
            <div className="detail-header">
              <span className="provider-icon-large">{getProviderIcon(selectedProvider.name)}</span>
              <div className="detail-title">
                <h2>{selectedProvider.name}</h2>
                <span
                  className="status-badge"
                  style={{ backgroundColor: getStatusColor(selectedProvider.status) }}
                >
                  {getStatusLabel(selectedProvider.status)}
                </span>
              </div>
            </div>

            <div className="detail-info">
              {selectedProvider.account && (
                <div className="info-row">
                  <span className="info-label">Account</span>
                  <span className="info-value">{selectedProvider.account}</span>
                </div>
              )}
              {selectedProvider.model && selectedProvider.model !== "Unknown" && (
                <div className="info-row">
                  <span className="info-label">Model</span>
                  <span className="info-value">{selectedProvider.model}</span>
                </div>
              )}
              <div className="info-row">
                <span className="info-label">Last Updated</span>
                <span className="info-value">{selectedProvider.updated_at}</span>
              </div>
            </div>

            {selectedProvider.needs_auth && (
              <div className="auth-required-card">
                <div className="auth-icon">🔐</div>
                <h3>Authentication Required</h3>
                <p>{selectedProvider.status_message || "Please login to view usage data."}</p>
                <button 
                  className="login-btn"
                  onClick={() => handleLogin(selectedProvider.cli_name)}
                  disabled={loggingIn === selectedProvider.cli_name}
                >
                  {loggingIn === selectedProvider.cli_name ? "Opening..." : `Login to ${selectedProvider.name}`}
                </button>
              </div>
            )}

            {selectedProvider.primary_usage && (
              <div className="usage-card">
                <div className="usage-card-header">
                  <h3>Session Usage</h3>
                  <span className="usage-percent-large">
                    {selectedProvider.primary_usage.used_percent.toFixed(1)}%
                  </span>
                </div>
                <div className="meter-bar-large">
                  <div
                    className="meter-fill"
                    style={getUsageBar(selectedProvider.primary_usage.used_percent)}
                  ></div>
                </div>
                <div className="usage-details">
                  <div className="usage-detail-item">
                    <span className="detail-label">Remaining</span>
                    <span className="detail-value">
                      {(100 - selectedProvider.primary_usage.used_percent).toFixed(1)}%
                    </span>
                  </div>
                  {selectedProvider.primary_usage.window_minutes && (
                    <div className="usage-detail-item">
                      <span className="detail-label">Window</span>
                      <span className="detail-value">
                        {selectedProvider.primary_usage.window_minutes} min
                      </span>
                    </div>
                  )}
                  {selectedProvider.primary_usage.resets_at && (
                    <div className="usage-detail-item full-width">
                      <span className="detail-label">Resets</span>
                      <span className="detail-value">{selectedProvider.primary_usage.resets_at}</span>
                    </div>
                  )}
                </div>
              </div>
            )}

            {selectedProvider.secondary_usage && (
              <div className="usage-card">
                <div className="usage-card-header">
                  <h3>Secondary Usage</h3>
                  <span className="usage-percent-large">
                    {selectedProvider.secondary_usage.used_percent.toFixed(1)}%
                  </span>
                </div>
                <div className="meter-bar-large">
                  <div
                    className="meter-fill"
                    style={getUsageBar(selectedProvider.secondary_usage.used_percent)}
                  ></div>
                </div>
              </div>
            )}

            {cost && cost.cost_usd > 0 && (
              <div className="usage-card">
                <h3>Cost Estimate</h3>
                <p className="cost-display">{formatCurrency(cost.cost_usd)}</p>
              </div>
            )}

            {selectedProvider.status === "error" && !selectedProvider.needs_auth && (
              <div className="error-card">
                <h4>⚠️ Error</h4>
                <p>{selectedProvider.status_message || "Failed to fetch usage data"}</p>
              </div>
            )}

            {selectedProvider.status_message && !selectedProvider.needs_auth && selectedProvider.status !== "error" && (
              <div className="info-card">
                <h4>ℹ️ Notice</h4>
                <p>{selectedProvider.status_message}</p>
              </div>
            )}
          </div>
        </main>

        <footer className="footer">
          <span>Last refresh: {formatTime(lastRefresh)}</span>
        </footer>
      </div>
    );
  }

  return (
    <div className="app">
      <header className="header">
        <div className="header-title">
          <h1>LLM Provider Tracker</h1>
          <span className="fetch-time">
            {lastRefresh ? `Updated: ${formatTime(lastRefresh)}` : ""}
            {isRefreshing && " (refreshing...)"}
          </span>
        </div>
        <div className="header-actions">
          <button onClick={() => loadUsage(true)} disabled={isRefreshing} className="refresh-btn">
            {isRefreshing ? "⟳" : "↻"} {isRefreshing ? "Loading..." : "Refresh"}
          </button>
        </div>
      </header>

      <nav className="tabs">
        <button className={activeTab === "usage" ? "active" : ""} onClick={() => setActiveTab("usage")}>
          Usage
        </button>
        <button className={activeTab === "costs" ? "active" : ""} onClick={() => setActiveTab("costs")}>
          Costs
        </button>
        <button className={activeTab === "settings" ? "active" : ""} onClick={() => setActiveTab("settings")}>
          Settings
        </button>
      </nav>

      <main className="content">
        {loading && !usage && (
          <div className="loading-state">
            <div className="spinner-large"></div>
            <p>Loading usage data...</p>
          </div>
        )}

        {error && (
          <div className="error-card">
            <h4>⚠️ Error</h4>
            <p>{error}</p>
            <button onClick={() => loadUsage(true)} className="retry-btn">
              Try Again
            </button>
          </div>
        )}

        {activeTab === "usage" && !loading && !error && usage && (
          <>
            <div className="stats-row">
              <div className="stat-card">
                <span className="stat-value">{usage.providers.length}</span>
                <span className="stat-label">Providers</span>
              </div>
              <div className="stat-card success">
                <span className="stat-value">
                  {usage.providers.filter(p => p.status === "healthy" && !p.needs_auth).length}
                </span>
                <span className="stat-label">Active</span>
              </div>
              <div className="stat-card warning">
                <span className="stat-value">
                  {usage.providers.filter(p => p.needs_auth).length}
                </span>
                <span className="stat-label">Need Login</span>
              </div>
              <div className="stat-card">
                <span className="stat-value">
                  {formatCurrency(usage.total_cost_usd)}
                </span>
                <span className="stat-label">Total Cost</span>
              </div>
            </div>

            {usage.providers.length === 0 ? (
              <div className="empty-state">
                <p>No providers enabled. Go to Settings to enable providers.</p>
              </div>
            ) : (
              <div className="providers-list">
                <h2>Your Providers</h2>
                <div className="provider-cards">
                  {usage.providers.map((provider) => {
                    const cost = getCostForProvider(provider.cli_name);
                    return (
                      <div
                        key={provider.cli_name}
                        className={`provider-card ${provider.needs_auth ? 'needs-auth' : ''}`}
                        onClick={() => setSelectedProvider(provider)}
                      >
                        <div className="provider-card-main">
                          <span className="provider-icon">{getProviderIcon(provider.name)}</span>
                          <div className="provider-info">
                            <h3>{provider.name}</h3>
                            {provider.account && (
                              <p className="provider-account">{provider.account}</p>
                            )}
                          </div>
                          <span
                            className="status-indicator"
                            style={{ backgroundColor: provider.needs_auth ? "#f59e0b" : getStatusColor(provider.status) }}
                            title={provider.needs_auth ? "Needs Login" : getStatusLabel(provider.status)}
                          ></span>
                        </div>

                        {provider.primary_usage && (
                          <div className="provider-usage">
                            <div className="usage-bar-container">
                              <div className="usage-bar-track">
                                <div
                                  className="usage-bar-fill"
                                  style={getUsageBar(provider.primary_usage.used_percent)}
                                ></div>
                              </div>
                              <span className="usage-percent">
                                {provider.primary_usage.used_percent.toFixed(1)}%
                              </span>
                            </div>
                            <span className="usage-label">Session</span>
                          </div>
                        )}

                        {provider.needs_auth && (
                          <div className="auth-hint">
                            <span>🔐</span>
                            <span>Click to login</span>
                          </div>
                        )}

                        {cost && cost.cost_usd > 0 && (
                          <div className="provider-cost">
                            <span className="cost-label">Cost:</span>
                            <span className="cost-value">{formatCurrency(cost.cost_usd)}</span>
                          </div>
                        )}

                        {provider.status === "error" && !provider.needs_auth && (
                          <p className="error-text">
                            {provider.status_message || "Failed to load"}
                          </p>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            )}
          </>
        )}

        {activeTab === "costs" && !loading && usage && (
          <div className="costs-view">
            <div className="total-cost-card">
              <h2>Total Estimated Cost</h2>
              <p className="total-cost-value">{formatCurrency(usage.total_cost_usd)}</p>
              <p className="total-cost-note">Based on local JSONL file analysis</p>
            </div>

            <div className="costs-breakdown">
              <h3>Cost by Provider</h3>
              {usage.costs.length === 0 ? (
                <p className="no-costs">No cost data available. Cost tracking requires local JSONL files.</p>
              ) : (
                <div className="cost-list">
                  {usage.costs.map((cost) => (
                    <div key={cost.provider} className="cost-item">
                      <span className="cost-provider">{cost.provider}</span>
                      <span className="cost-amount">{formatCurrency(cost.cost_usd)}</span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}

        {activeTab === "settings" && settings && (
          <div className="settings-view">
            <div className="settings-section">
              <h3>Auto Refresh</h3>
              <div className="setting-row">
                <label className="toggle-label">
                  <input
                    type="checkbox"
                    checked={settings.auto_refresh}
                    onChange={(e) => saveSettings({ ...settings, auto_refresh: e.target.checked })}
                  />
                  <span>Enable auto-refresh</span>
                </label>
              </div>
              {settings.auto_refresh && (
                <div className="setting-row">
                  <label>Refresh interval:</label>
                  <select
                    value={settings.refresh_interval_seconds}
                    onChange={(e) => saveSettings({ ...settings, refresh_interval_seconds: parseInt(e.target.value) })}
                  >
                    <option value="30">30 seconds</option>
                    <option value="60">1 minute</option>
                    <option value="300">5 minutes</option>
                    <option value="600">10 minutes</option>
                  </select>
                </div>
              )}
            </div>

            <div className="settings-section">
              <h3>Enabled Providers</h3>
              <p className="setting-description">Select which providers to monitor</p>
              <div className="provider-toggles">
                {allProviders.map((provider) => (
                  <label key={provider.cli_name} className="provider-toggle">
                    <input
                      type="checkbox"
                      checked={settings.enabled_providers.includes(provider.cli_name)}
                      onChange={() => toggleProvider(provider.cli_name)}
                    />
                    <span className="toggle-icon">{provider.icon}</span>
                    <span className="toggle-name">{provider.name}</span>
                  </label>
                ))}
              </div>
              <button
                className="select-all-btn"
                onClick={() => saveSettings({
                  ...settings,
                  enabled_providers: allProviders.map(p => p.cli_name)
                })}
              >
                Select All
              </button>
            </div>

            <div className="settings-section">
              <h3>About</h3>
              <p className="about-text">
                LLM Provider Tracker v0.1.0<br/>
                Built with Tauri + React
              </p>
            </div>
          </div>
        )}
      </main>

      <footer className="footer">
        <span>LLM Provider Tracker v0.1.0</span>
      </footer>
    </div>
  );
}

export default App;
