import type { Metadata } from "next";
import Link from "next/link";
import { defaultTenantId, formatDateTime, getReplay } from "@/lib/ifayApi";
import ReinferencePanel from "./ReinferencePanel";

export const metadata: Metadata = {
  title: "Replay Result | IFAY Platform",
  description: "Original vs replay comparison",
};

type PageProps = {
  params: Promise<{ decisionId: string }>;
};

export default async function ReplayDetailPage({ params }: PageProps) {
  const { decisionId } = await params;
  const decoded = decodeURIComponent(decisionId);

  let replay: Awaited<ReturnType<typeof getReplay>> | null = null;
  let errorMessage: string | null = null;

  try {
    replay = await getReplay(defaultTenantId, decoded);
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "Failed to replay decision";
  }

  if (errorMessage) {
    return (
      <div className="space-y-4">
        <div className="flex items-center gap-3">
          <Link
            href="/replay"
            className="rounded-lg border border-gray-300 px-3 py-1.5 text-sm font-medium text-gray-700 hover:bg-gray-50 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            ← Back to Replay List
          </Link>
        </div>
        <div className="rounded-2xl border border-red-200 bg-red-50 p-5 text-red-700 dark:border-red-800/40 dark:bg-red-900/20 dark:text-red-200">
          <h1 className="text-lg font-semibold">Replay failed</h1>
          <p className="mt-2 text-sm">{errorMessage}</p>
        </div>
      </div>
    );
  }

  if (!replay) {
    return null;
  }

  const isBaselineReused = replay.replay_status === "baseline_reused";
  const isLegacyIncompatible = replay.replay_status === "legacy_incompatible";

  return (
    <div className="space-y-6">
      {/* Navigation bar */}
      <div className="flex flex-wrap items-center gap-3">
        <Link
          href="/replay"
          className="rounded-lg border border-gray-300 px-3 py-1.5 text-sm font-medium text-gray-700 hover:bg-gray-50 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
        >
          ← Back to Replay List
        </Link>
        <Link
          href={`/decisions/${encodeURIComponent(decoded)}`}
          className="rounded-lg border border-gray-300 px-3 py-1.5 text-sm font-medium text-gray-700 hover:bg-gray-50 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
        >
          View Decision Detail
        </Link>
        <Link
          href={`/audit/${encodeURIComponent(decoded)}`}
          className="rounded-lg border border-gray-300 px-3 py-1.5 text-sm font-medium text-gray-700 hover:bg-gray-50 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
        >
          View Audit Trail
        </Link>
      </div>

      {/* Header */}
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h1 className="text-xl font-semibold text-gray-900 dark:text-white">Replay Result</h1>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">Decision {replay.decision_id}</p>
      </div>

      {/* Status badge bar */}
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <div className="flex flex-wrap items-center gap-3">
          <span
            className={`rounded-full px-3 py-1 text-sm font-medium ${
              isBaselineReused
                ? "bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-200"
                : isLegacyIncompatible
                  ? "bg-amber-100 text-amber-700 dark:bg-amber-900/30 dark:text-amber-200"
                  : "bg-blue-100 text-blue-700 dark:bg-blue-900/30 dark:text-blue-200"
            }`}
          >
            {isBaselineReused
              ? "Attested Baseline"
              : isLegacyIncompatible
                ? "Legacy Baseline (Not Comparable)"
                : "Replay Review"}
          </span>
          <span className="text-sm text-gray-600 dark:text-gray-300">
            Strategy: {replay.replay_strategy}
          </span>
          <span className="text-sm text-gray-600 dark:text-gray-300">
            Replay kernel events: {replay.replay_kernel_event_count}
          </span>
          <span className="text-sm text-gray-600 dark:text-gray-300">
            Trace ID: {replay.replay_trace_id}
          </span>
        </div>
      </div>

      {/* Original vs Replay comparison */}
      <div className="grid gap-4 lg:grid-cols-2">
        <ComparisonCard
          title="Original"
          score={replay.original_score}
          fingerprint={replay.original_fingerprint}
          timestamp={replay.replay_timestamp_start}
        />
        <ComparisonCard
          title="Replay"
          score={replay.replay_score}
          fingerprint={replay.replay_fingerprint}
          timestamp={replay.replay_timestamp_end}
        />
      </div>

      {/* Re-inference panel with Run / Export buttons */}
      <ReinferencePanel tenantId={defaultTenantId} decisionId={decoded} />
    </div>
  );
}

function ComparisonCard({
  title,
  score,
  fingerprint,
  timestamp,
}: {
  title: string;
  score: number;
  fingerprint: string;
  timestamp: number;
}) {
  return (
    <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
      <p className="text-sm font-medium text-gray-500 dark:text-gray-400">{title} Output</p>
      <p className="mt-2 text-2xl font-semibold text-gray-900 dark:text-white">{score.toFixed(6)}</p>
      <p className="mt-3 break-all font-mono text-xs text-gray-600 dark:text-gray-300">{fingerprint}</p>
      <p className="mt-2 text-xs text-gray-500 dark:text-gray-400">{formatDateTime(timestamp)}</p>
    </div>
  );
}
