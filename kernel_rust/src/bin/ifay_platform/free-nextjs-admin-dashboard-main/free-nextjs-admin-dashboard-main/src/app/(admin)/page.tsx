import type { Metadata } from "next";
import React from "react";
import Link from "next/link";
import {
  defaultTenantId,
  formatDateTime,
  getDashboardSummary,
  getViewModeEvents,
} from "@/lib/ifayApi";

export const metadata: Metadata = {
  title: "IFAY Platform Dashboard",
  description: "Deterministic execution and trust summary",
};

export default async function DashboardPage() {
  let summary: Awaited<ReturnType<typeof getDashboardSummary>> | null = null;
  let errorMessage: string | null = null;
  let modeEvents: Awaited<ReturnType<typeof getViewModeEvents>> | null = null;
  let modeEventsError: string | null = null;

  try {
    summary = await getDashboardSummary(defaultTenantId);
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "Failed to load dashboard data";
  }

  try {
    modeEvents = await getViewModeEvents(6);
  } catch (error) {
    modeEventsError = error instanceof Error ? error.message : "Failed to load mode history";
  }

  if (errorMessage) {
    return (
      <div className="rounded-2xl border border-red-200 bg-red-50 p-5 text-red-700 dark:border-red-800/40 dark:bg-red-900/20 dark:text-red-200">
        <h1 className="text-lg font-semibold">Dashboard unavailable</h1>
        <p className="mt-2 text-sm">{errorMessage}</p>
        <p className="mt-2 text-xs opacity-80">
          Verify IFAY API server is running and reachable from this Next.js app at NEXT_PUBLIC_IFAY_API_BASE_URL.
        </p>
      </div>
    );
  }

  if (!summary) {
    return (
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <p className="text-sm text-gray-600 dark:text-gray-300">No dashboard data available.</p>
      </div>
    );
  }

  const replayRate = `${(summary.replay_verification_success_rate_30d * 100).toFixed(2)}%`;
  const systemHealthy = summary.system_status.toLowerCase() === "healthy";

  const cards = [
    { label: "Models Registered", value: summary.models_registered_total },
    { label: "Active Model Versions", value: summary.active_model_versions },
    { label: "Decisions (24h)", value: summary.decisions_today },
    { label: "Decisions (30d)", value: summary.decisions_30d },
    { label: "Replay Success (30d)", value: replayRate },
  ];

  return (
    <div className="space-y-6">
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-xl font-semibold text-gray-800 dark:text-white/90">Platform Dashboard</h1>
            <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
              Tenant {summary.tenant_id} · deterministic execution trust view
            </p>
          </div>
          <div className="flex flex-wrap gap-2 text-xs font-medium">
            <span
              className={`rounded-full px-3 py-1 ${
                systemHealthy
                  ? "bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-200"
                  : "bg-yellow-100 text-yellow-700 dark:bg-yellow-900/30 dark:text-yellow-200"
              }`}
            >
              {systemHealthy ? "System Healthy" : "System Degraded"}
            </span>
            <span
              className={`rounded-full px-3 py-1 ${
                summary.deterministic_guarantee
                  ? "bg-brand-100 text-brand-700 dark:bg-brand-900/30 dark:text-brand-200"
                  : "bg-red-100 text-red-700 dark:bg-red-900/30 dark:text-red-200"
              }`}
            >
              {summary.deterministic_guarantee
                ? "Deterministic Guarantee Enabled"
                : "Deterministic Guarantee Disabled"}
            </span>
            <span className="rounded-full bg-gray-100 px-3 py-1 text-gray-700 dark:bg-gray-800 dark:text-gray-200">
              Kernel Execution {summary.kernel_execution_enabled ? "On" : "Off"}
            </span>
            <span
              className={`rounded-full px-3 py-1 ${
                summary.view_mode === "safe"
                  ? "bg-amber-100 text-amber-700 dark:bg-amber-900/30 dark:text-amber-200"
                  : "bg-brand-100 text-brand-700 dark:bg-brand-900/30 dark:text-brand-200"
              }`}
            >
              View Mode: {summary.view_mode === "safe" ? "Safe" : "Dev"}
            </span>
            <span className="rounded-full bg-gray-100 px-3 py-1 text-gray-700 dark:bg-gray-800 dark:text-gray-200">
              Trust Signal: {summary.replay_verification_success_rate_30d >= 0.99 ? "Strong" : "Review Needed"}
            </span>
          </div>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
        {cards.map((card) => (
          <div
            key={card.label}
            className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]"
          >
            <p className="text-sm text-gray-500 dark:text-gray-400">{card.label}</p>
            <p className="mt-2 text-2xl font-semibold text-gray-900 dark:text-white">{card.value}</p>
          </div>
        ))}
      </div>

      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h2 className="text-base font-semibold text-gray-900 dark:text-white">Analytics Quick Links</h2>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
          Jump directly to operational, fairness, governance, and stress sections.
        </p>
        <div className="mt-3 flex flex-wrap gap-2">
          <Link
            href="/analytics#performance-trends"
            className="rounded-lg border border-gray-300 px-3 py-1.5 text-xs font-medium text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Performance Trends
          </Link>
          <Link
            href="/analytics#fairness-gaps"
            className="rounded-lg border border-gray-300 px-3 py-1.5 text-xs font-medium text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Fairness Gaps
          </Link>
          <Link
            href="/analytics#operational-signals"
            className="rounded-lg border border-gray-300 px-3 py-1.5 text-xs font-medium text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Operational Signals
          </Link>
          <Link
            href="/analytics#retention"
            className="rounded-lg border border-gray-300 px-3 py-1.5 text-xs font-medium text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Governance Retention
          </Link>
          <Link
            href="/analytics#stress-utility"
            className="rounded-lg border border-gray-300 px-3 py-1.5 text-xs font-medium text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Stress & Utility
          </Link>
          <Link
            href="/analytics#reproducibility"
            className="rounded-lg border border-gray-300 px-3 py-1.5 text-xs font-medium text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Reproducibility
          </Link>
        </div>
      </div>

      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-base font-semibold text-gray-900 dark:text-white">Mode History</h2>
          {modeEvents && (
            <span className="text-xs text-gray-500 dark:text-gray-400">
              Showing {modeEvents.items.length} of {modeEvents.total}
            </span>
          )}
        </div>

        {modeEventsError && (
          <p className="mt-3 text-sm text-amber-700 dark:text-amber-300">{modeEventsError}</p>
        )}

        {!modeEventsError && (modeEvents?.items.length ?? 0) === 0 && (
          <p className="mt-3 text-sm text-gray-500 dark:text-gray-400">No mode changes recorded yet.</p>
        )}

        {!modeEventsError && (modeEvents?.items.length ?? 0) > 0 && (
          <div className="mt-3 overflow-hidden rounded-xl border border-gray-200 dark:border-gray-800">
            <table className="min-w-full text-sm">
              <thead className="bg-gray-50 dark:bg-gray-900/30">
                <tr className="text-left text-gray-600 dark:text-gray-300">
                  <th className="px-3 py-2 font-medium">Time</th>
                  <th className="px-3 py-2 font-medium">Change</th>
                  <th className="px-3 py-2 font-medium">Actor</th>
                  <th className="px-3 py-2 font-medium">Reason</th>
                </tr>
              </thead>
              <tbody>
                {modeEvents?.items.map((event) => (
                  <tr key={`${event.timestamp_ms}-${event.actor}`} className="border-t border-gray-200 dark:border-gray-800">
                    <td className="px-3 py-2 text-xs">{formatDateTime(event.timestamp_ms)}</td>
                    <td className="px-3 py-2 text-xs">
                      {event.previous_mode} → {event.new_mode}
                    </td>
                    <td className="px-3 py-2 text-xs">{event.actor}</td>
                    <td className="px-3 py-2 text-xs">{event.reason}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}
