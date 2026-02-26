import type { Metadata } from "next";
import Link from "next/link";
import { defaultTenantId, formatDateTime, getDecisions, getHiddenPanels } from "@/lib/ifayApi";

export const metadata: Metadata = {
  title: "Replay | IFAY Platform",
  description: "Replay a prior decision and verify deterministic execution",
};

type PageProps = {
  searchParams: Promise<{ decision_id?: string }>;
};

export default async function ReplayIndexPage({ searchParams }: PageProps) {
  const { decision_id: decisionFilter } = await searchParams;

  let data: Awaited<ReturnType<typeof getDecisions>> | null = null;
  let errorMessage: string | null = null;

  try {
    data = await getDecisions(defaultTenantId, { limit: 100 });
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "Failed to load decisions for replay";
  }

  if (errorMessage) {
    return (
      <div className="rounded-2xl border border-red-200 bg-red-50 p-5 text-red-700 dark:border-red-800/40 dark:bg-red-900/20 dark:text-red-200">
        <h1 className="text-lg font-semibold">Replay unavailable</h1>
        <p className="mt-2 text-sm">{errorMessage}</p>
      </div>
    );
  }

  const hiddenPanels = await getHiddenPanels(defaultTenantId).catch(() => null);
  const hiddenModelIds = new Set((hiddenPanels?.items ?? []).flatMap((panel) => panel.model_ids));

  const items = (data?.items ?? []).filter((item) => {
    if (hiddenModelIds.has(item.model_id)) {
      return false;
    }
    if (!decisionFilter) {
      return true;
    }
    return item.decision_id.includes(decisionFilter);
  });

  return (
    <div className="space-y-6">
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h1 className="text-xl font-semibold text-gray-900 dark:text-white">Replay</h1>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
          Choose a decision to compare original output and replay output
        </p>
        <form className="mt-4 flex flex-wrap gap-2" method="get">
          <input
            name="decision_id"
            defaultValue={decisionFilter || ""}
            placeholder="Filter by decision_id"
            className="min-w-72 rounded-xl border border-gray-300 bg-white px-3 py-2 text-sm dark:border-gray-700 dark:bg-gray-900"
          />
          <button
            type="submit"
            className="rounded-xl bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700"
          >
            Filter
          </button>
        </form>
      </div>

      <div className="overflow-hidden rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-white/[0.03]">
        <div className="overflow-x-auto">
          <table className="min-w-full text-sm">
            <thead className="bg-gray-50 dark:bg-gray-900/30">
              <tr className="text-left text-gray-600 dark:text-gray-300">
                <th className="px-4 py-3 font-medium">Decision ID</th>
                <th className="px-4 py-3 font-medium">Timestamp</th>
                <th className="px-4 py-3 font-medium">Model</th>
                <th className="px-4 py-3 font-medium">Current Replay State</th>
                <th className="px-4 py-3 font-medium">Action</th>
              </tr>
            </thead>
            <tbody>
              {items.map((item) => (
                <tr key={item.decision_id} className="border-t border-gray-200 dark:border-gray-800">
                  <td className="px-4 py-3 font-mono text-xs">{item.decision_id}</td>
                  <td className="px-4 py-3">{formatDateTime(item.timestamp_ms)}</td>
                  <td className="px-4 py-3 font-mono text-xs">{item.model_id}</td>
                  <td className="px-4 py-3">{item.replay_status}</td>
                  <td className="px-4 py-3">
                    <Link
                      href={`/replay/${encodeURIComponent(item.decision_id)}`}
                      className="rounded-lg bg-brand-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-brand-700"
                    >
                      Replay
                    </Link>
                  </td>
                </tr>
              ))}
              {items.length === 0 && (
                <tr>
                  <td colSpan={5} className="px-4 py-8 text-center text-gray-500 dark:text-gray-400">
                    No decisions available for replay.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
