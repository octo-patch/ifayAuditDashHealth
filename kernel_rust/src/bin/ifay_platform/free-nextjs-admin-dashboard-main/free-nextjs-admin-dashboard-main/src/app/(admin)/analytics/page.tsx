import type { Metadata } from "next";
import Link from "next/link";
import AnalyticsVisuals from "@/components/platform/AnalyticsVisuals";
import AnalyticsBlueprintControls from "@/components/platform/AnalyticsBlueprintControls";
import {
  defaultTenantId,
  formatDateTime,
  getGovernanceRetention,
  getModels,
  getPhase3Analytics,
  getPhase4Operational,
  getPhase6Stress,
  getReproducibilityManifest,
} from "@/lib/ifayApi";

export const metadata: Metadata = {
  title: "Analytics | IFAY Platform",
  description: "Operational, fairness, governance, and stress-testing visualization",
};

type PageProps = {
  searchParams: Promise<{
    model_id?: string;
    risk_tier?: string;
    clinical_unit?: string;
  }>;
};

export default async function AnalyticsPage({ searchParams }: PageProps) {
  const filters = await searchParams;

  const modelResult = await getModels(defaultTenantId).catch((error) => ({
    error: error instanceof Error ? error.message : "Failed to load models",
    items: [],
  }));

  const modelIds = "items" in modelResult ? modelResult.items.map((m) => m.model_id) : [];

  const selectedModelId = filters.model_id && modelIds.includes(filters.model_id)
    ? filters.model_id
    : modelIds[0] ?? undefined;

  const [phase3Res, phase4Res, retentionRes, phase6Res, reproRes] = await Promise.all([
    getPhase3Analytics(defaultTenantId, selectedModelId, 6).catch(() => null),
    getPhase4Operational(defaultTenantId, selectedModelId, 6).catch(() => null),
    getGovernanceRetention(defaultTenantId, 6).catch(() => null),
    getPhase6Stress(defaultTenantId, selectedModelId, 6).catch(() => null),
    selectedModelId ? getReproducibilityManifest(defaultTenantId, selectedModelId).catch(() => null) : Promise.resolve(null),
  ]);

  const phase3 = phase3Res?.items?.[0] ?? null;
  const phase4 = phase4Res?.items?.[0] ?? null;
  const retention = retentionRes?.items?.[0] ?? null;
  const phase6 = phase6Res?.items?.[0] ?? null;
  const repro = reproRes?.manifest ?? null;

  const hasAnyData = Boolean(phase3 || phase4 || retention || phase6 || repro);

  return (
    <div className="space-y-6">
      <nav aria-label="Skip links" className="sr-only focus-within:not-sr-only">
        <ul className="flex flex-wrap gap-2 rounded-xl border border-gray-200 bg-white p-2 dark:border-gray-800 dark:bg-gray-900">
          <li>
            <Link
              href="/analytics#performance-trends"
              className="rounded-md px-2 py-1 text-xs font-medium text-gray-700 hover:bg-gray-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500 dark:text-gray-200 dark:hover:bg-gray-800"
            >
              Skip to performance trends
            </Link>
          </li>
          <li>
            <Link
              href="/analytics#fairness-gaps"
              className="rounded-md px-2 py-1 text-xs font-medium text-gray-700 hover:bg-gray-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500 dark:text-gray-200 dark:hover:bg-gray-800"
            >
              Skip to fairness gaps
            </Link>
          </li>
          <li>
            <Link
              href="/analytics#operational-signals"
              className="rounded-md px-2 py-1 text-xs font-medium text-gray-700 hover:bg-gray-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500 dark:text-gray-200 dark:hover:bg-gray-800"
            >
              Skip to operational signals
            </Link>
          </li>
          <li>
            <Link
              href="/analytics#retention"
              className="rounded-md px-2 py-1 text-xs font-medium text-gray-700 hover:bg-gray-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500 dark:text-gray-200 dark:hover:bg-gray-800"
            >
              Skip to retention
            </Link>
          </li>
          <li>
            <Link
              href="/analytics#stress-utility"
              className="rounded-md px-2 py-1 text-xs font-medium text-gray-700 hover:bg-gray-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500 dark:text-gray-200 dark:hover:bg-gray-800"
            >
              Skip to stress and utility
            </Link>
          </li>
          <li>
            <Link
              href="/analytics#reproducibility"
              className="rounded-md px-2 py-1 text-xs font-medium text-gray-700 hover:bg-gray-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500 dark:text-gray-200 dark:hover:bg-gray-800"
            >
              Skip to reproducibility
            </Link>
          </li>
        </ul>
      </nav>

      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h1 className="text-xl font-semibold text-gray-800 dark:text-white/90">Analytics</h1>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
          Live analytics and governance insights in the IFAY dashboard.
        </p>
        <div className="mt-3 flex flex-wrap gap-2 text-xs font-medium">
          <span className="rounded-full bg-brand-100 px-3 py-1 text-brand-700 dark:bg-brand-900/30 dark:text-brand-200">
            Tenant: {defaultTenantId}
          </span>
          <span className="rounded-full bg-gray-100 px-3 py-1 text-gray-700 dark:bg-gray-800 dark:text-gray-200">
            Model: {selectedModelId ?? "none"}
          </span>
          <span className="rounded-full bg-gray-100 px-3 py-1 text-gray-700 dark:bg-gray-800 dark:text-gray-200">
            Last update: {formatDateTime(Math.max(
              phase3?.computed_at_ms ?? 0,
              phase4?.computed_at_ms ?? 0,
              retention?.computed_at_ms ?? 0,
              phase6?.computed_at_ms ?? 0,
              repro?.generated_at_ms ?? 0,
            ))}
          </span>
        </div>
      </div>

      <div className="sticky top-20 z-10 rounded-2xl border border-gray-200 bg-white/95 p-3 backdrop-blur dark:border-gray-800 dark:bg-gray-900/90">
        <div className="flex flex-wrap items-center gap-2">
          <span className="px-2 text-xs font-medium text-gray-500 dark:text-gray-400">Jump to:</span>
          <Link
            href="/analytics#performance-trends"
            className="rounded-lg border border-gray-300 px-3 py-1 text-xs font-medium text-gray-700 hover:bg-gray-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Trends
          </Link>
          <Link
            href="/analytics#fairness-gaps"
            className="rounded-lg border border-gray-300 px-3 py-1 text-xs font-medium text-gray-700 hover:bg-gray-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Fairness
          </Link>
          <Link
            href="/analytics#operational-signals"
            className="rounded-lg border border-gray-300 px-3 py-1 text-xs font-medium text-gray-700 hover:bg-gray-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Operational
          </Link>
          <Link
            href="/analytics#retention"
            className="rounded-lg border border-gray-300 px-3 py-1 text-xs font-medium text-gray-700 hover:bg-gray-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Retention
          </Link>
          <Link
            href="/analytics#stress-utility"
            className="rounded-lg border border-gray-300 px-3 py-1 text-xs font-medium text-gray-700 hover:bg-gray-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Stress & Utility
          </Link>
          <Link
            href="/analytics#reproducibility"
            className="rounded-lg border border-gray-300 px-3 py-1 text-xs font-medium text-gray-700 hover:bg-gray-100 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-500 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Reproducibility
          </Link>
        </div>
      </div>

      <AnalyticsBlueprintControls
        tenantId={defaultTenantId}
        modelOptions={modelIds}
        selectedModelId={selectedModelId}
        selectedRiskTier={filters.risk_tier}
        selectedClinicalUnit={filters.clinical_unit}
      />

      {!hasAnyData ? (
        <div className="rounded-2xl border border-amber-200 bg-amber-50 p-5 text-amber-700 dark:border-amber-800/40 dark:bg-amber-900/20 dark:text-amber-200">
          <h2 className="text-base font-semibold">No analytics snapshots yet</h2>
          <p className="mt-2 text-sm">
            Run analytics compute endpoints first (`/analytics/phase3/compute`, `/analytics/phase4/compute`, `/governance/retention/compute`, `/analytics/phase6/stress/compute`) to populate these visualizations.
          </p>
        </div>
      ) : (
        <AnalyticsVisuals
          phase3={phase3}
          phase4={phase4}
          retention={retention}
          phase6={phase6}
          repro={repro}
        />
      )}
    </div>
  );
}
