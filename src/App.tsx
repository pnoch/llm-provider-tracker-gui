import { useState, useEffect, useCallback } from "react";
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
  const [error, setError] = useState<string | null>(null);
  const [selectedProvider, setSelectedProvider] = useState<ProviderUsage | null>(null);
  const [lastRefresh, setLastRefresh] = useState<Date | null>(null);
  const [loggingIn, setLoggingIn] = useState<string | null>(null);

  const loadUsage = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const result = await invoke<UsageResponse>("get_usage");
      setUsage(result);
      setLastRefresh(new Date());
      setSelectedProvider(null);
    } catch (err) {
      setError(getFriendlyError(String(err)));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadUsage();
  }, [loadUsage]);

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

  if (selectedProvider) {
    return (
      <div className="app">
        <header className="header">
          <div className="header-title">
            <button className="back-button" onClick={() => setSelectedProvider(null)}>
              ← Back
            </button>
          </div>
          <div className="header-actions">
            <button onClick={loadUsage} disabled={loading} className="refresh-btn">
              {loading ? "⟳" : "↻"} Refresh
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
                  onClick={() => handleLogin(selectedProvider.name.toLowerCase())}
                  disabled={loggingIn === selectedProvider.name.toLowerCase()}
                >
                  {loggingIn === selectedProvider.name.toLowerCase() ? "Opening..." : `Login to ${selectedProvider.name}`}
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
          {lastRefresh && (
            <span className="fetch-time">Last updated: {formatTime(lastRefresh)}</span>
          )}
        </div>
        <div className="header-actions">
          <button onClick={loadUsage} disabled={loading} className="refresh-btn">
            {loading ? "⟳" : "↻"} {loading ? "Loading..." : "Refresh"}
          </button>
        </div>
      </header>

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
            <button onClick={loadUsage} className="retry-btn">
              Try Again
            </button>
          </div>
        )}

        {!loading && !error && usage && (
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
              <div className="stat-card error">
                <span className="stat-value">
                  {usage.providers.filter(p => p.status === "error" && !p.needs_auth).length}
                </span>
                <span className="stat-label">Errors</span>
              </div>
            </div>

            {usage.providers.length === 0 ? (
              <div className="empty-state">
                <p>No providers configured. Add a provider to get started.</p>
              </div>
            ) : (
              <div className="providers-list">
                <h2>Your Providers</h2>
                <div className="provider-cards">
                  {usage.providers.map((provider) => (
                      <div
                        key={provider.name}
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

                        {provider.status === "error" && !provider.needs_auth && (
                          <p className="error-text">
                            {provider.status_message || "Failed to load"}
                          </p>
                        )}
                      </div>
                  ))}
                </div>
              </div>
            )}
          </>
        )}
      </main>

      <footer className="footer">
        <span>LLM Provider Tracker v0.1.0</span>
      </footer>
    </div>
  );
}

export default App;
