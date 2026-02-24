import type { Metadata } from "next";
import { defaultTenantId, formatDateTime, getReplay } from "@/lib/ifayApi";

export const metadata: Metadata = {
  title: "Replay Result | IFAY Platform",
  description: "Original vs replay comparison",
};

type PageProps = {
  params: Promise<{ decisionId: string }>;
};

export default async function ReplayDetailPage({ params }: PageProps) {
  const { decisionId } = await params;

  let replay: Awaited<ReturnType<typeof getReplay>> | null = null;
  let errorMessage: string | null = null;

  try {
    replay = await getReplay(defaultTenantId, decodeURIComponent(decisionId));
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "Failed to replay decision";
  }

  if (errorMessage) {
    return (
      <div className="rounded-2xl border border-red-200 bg-red-50 p-5 text-red-700 dark:border-red-800/40 dark:bg-red-900/20 dark:text-red-200">
        <h1 className="text-lg font-semibold">Replay failed</h1>
        <p className="mt-2 text-sm">{errorMessage}</p>
      </div>
    );
  }

  if (!replay) {
    return null;
  }

  const isDeterministic = replay.replay_status === "deterministic_verified";
  const isAttested = replay.replay_status === "attested_only";

  return (
    <div className="space-y-6">
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h1 className="text-xl font-semibold text-gray-900 dark:text-white">Replay Result</h1>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">Decision {replay.decision_id}</p>
      </div>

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

      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <div className="flex flex-wrap items-center gap-3">
          <span
            className={`rounded-full px-3 py-1 text-sm font-medium ${
              isDeterministic
                ? "bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-200"
                : isAttested
                  ? "bg-blue-100 text-blue-700 dark:bg-blue-900/30 dark:text-blue-200"
                  : "bg-red-100 text-red-700 dark:bg-red-900/30 dark:text-red-200"
            }`}
          >
            {isDeterministic
              ? "✅ Deterministic Verified"
              : isAttested
                ? "🛡️ Attested External"
                : "❌ Replay Mismatch"}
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
