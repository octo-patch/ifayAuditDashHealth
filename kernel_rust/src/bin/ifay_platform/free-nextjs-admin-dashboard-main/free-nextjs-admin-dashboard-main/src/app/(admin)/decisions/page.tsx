import type { Metadata } from "next";
import Link from "next/link";
import { defaultTenantId, formatDateTime, getDecisions, getHiddenPanels } from "@/lib/ifayApi";

export const metadata: Metadata = {
  title: "Decisions | IFAY Platform",
  description: "Execution log and replay status",
};

type PageProps = {
  searchParams: Promise<{
    model_id?: string;
    from?: string;
    to?: string;
    limit?: string;
  }>;
};

export default async function DecisionsPage({ searchParams }: PageProps) {
  const filters = await searchParams;

  const parsedFrom = filters.from ? Number(filters.from) : undefined;
  const parsedTo = filters.to ? Number(filters.to) : undefined;
  const parsedLimit = filters.limit ? Number(filters.limit) : 100;

  let data: Awaited<ReturnType<typeof getDecisions>> | null = null;
  let errorMessage: string | null = null;

  try {
    data = await getDecisions(defaultTenantId, {
      modelId: filters.model_id || undefined,
      from: Number.isFinite(parsedFrom) ? parsedFrom : undefined,
      to: Number.isFinite(parsedTo) ? parsedTo : undefined,
      limit: Number.isFinite(parsedLimit) ? Math.min(Math.max(parsedLimit || 100, 1), 200) : 100,
    });
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "Failed to load decisions";
  }

  if (errorMessage) {
    return (
      <div className="rounded-2xl border border-red-200 bg-red-50 p-5 text-red-700 dark:border-red-800/40 dark:bg-red-900/20 dark:text-red-200">
        <h1 className="text-lg font-semibold">Decisions unavailable</h1>
        <p className="mt-2 text-sm">{errorMessage}</p>
      </div>
    );
  }

  const items = data?.items ?? [];
  const hiddenPanels = await getHiddenPanels(defaultTenantId).catch(() => null);
  const hiddenModelIds = new Set((hiddenPanels?.items ?? []).flatMap((panel) => panel.model_ids));
  const visibleItems = items.filter((item) => !hiddenModelIds.has(item.model_id));

  return (
    <div className="space-y-6">
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h1 className="text-xl font-semibold text-gray-800 dark:text-white/90">Decisions</h1>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
          Execution log for tenant {defaultTenantId}
        </p>
        <form className="mt-4 grid gap-3 md:grid-cols-4" method="get">
          <input
            name="model_id"
            defaultValue={filters.model_id || ""}
            placeholder="Filter by model_id"
            className="rounded-xl border border-gray-300 bg-white px-3 py-2 text-sm dark:border-gray-700 dark:bg-gray-900"
          />
          <input
            name="from"
            defaultValue={filters.from || ""}
            placeholder="From epoch ms"
            className="rounded-xl border border-gray-300 bg-white px-3 py-2 text-sm dark:border-gray-700 dark:bg-gray-900"
          />
          <input
            name="to"
            defaultValue={filters.to || ""}
            placeholder="To epoch ms"
            className="rounded-xl border border-gray-300 bg-white px-3 py-2 text-sm dark:border-gray-700 dark:bg-gray-900"
          />
          <div className="flex gap-2">
            <input
              name="limit"
              type="number"
              min={1}
              max={200}
              defaultValue={filters.limit || "100"}
              className="w-28 rounded-xl border border-gray-300 bg-white px-3 py-2 text-sm dark:border-gray-700 dark:bg-gray-900"
            />
            <button
              type="submit"
              className="rounded-xl bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700"
            >
              Apply
            </button>
          </div>
        </form>
      </div>

      <div className="overflow-hidden rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-white/[0.03]">
        <div className="overflow-x-auto">
          <table className="min-w-full text-sm">
            <thead className="bg-gray-50 dark:bg-gray-900/30">
              <tr className="text-left text-gray-600 dark:text-gray-300">
                <th className="px-4 py-3 font-medium">Decision ID</th>
                <th className="px-4 py-3 font-medium">Model</th>
                <th className="px-4 py-3 font-medium">Timestamp</th>
                <th className="px-4 py-3 font-medium">Input Summary</th>
                <th className="px-4 py-3 font-medium">Output</th>
                <th className="px-4 py-3 font-medium">Runtime</th>
                <th className="px-4 py-3 font-medium">Runtime Status</th>
                <th className="px-4 py-3 font-medium">Replay Policy</th>
                <th className="px-4 py-3 font-medium">Triggered By</th>
                <th className="px-4 py-3 font-medium">Compliance</th>
                <th className="px-4 py-3 font-medium">Alteration</th>
                <th className="px-4 py-3 font-medium">Replay Status</th>
                <th className="px-4 py-3 font-medium">Precision</th>
              </tr>
            </thead>
            <tbody>
              {visibleItems.map((item) => (
                <tr key={item.decision_id} className="border-t border-gray-200 dark:border-gray-800">
                  <td className="px-4 py-3">
                    <Link
                      href={`/decisions/${encodeURIComponent(item.decision_id)}`}
                      className="font-medium text-brand-600 hover:underline dark:text-brand-400"
                    >
                      {item.decision_id}
                    </Link>
                  </td>
                  <td className="px-4 py-3 font-mono text-xs">{item.model_id}</td>
                  <td className="px-4 py-3">{formatDateTime(item.timestamp_ms)}</td>
                  <td className="px-4 py-3">{item.input_summary}</td>
                  <td className="px-4 py-3">{item.output_score.toFixed(6)}</td>
                  <td className="px-4 py-3 text-xs">
                    {item.execution_mode} · {item.runtime_target}
                  </td>
                  <td className="px-4 py-3 text-xs">
                    {item.runtime_status} · {item.runtime_latency_ms}ms
                    {item.fallback_applied ? " · fallback" : ""}
                  </td>
                  <td className="px-4 py-3 text-xs">{item.replay_policy}</td>
                  <td className="px-4 py-3">{item.triggered_by}</td>
                  <td className="px-4 py-3">
                    <span
                      className={`rounded-full px-2.5 py-1 text-xs font-medium ${
                        item.compliance_status === "compliant"
                          ? "bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-200"
                          : "bg-amber-100 text-amber-700 dark:bg-amber-900/30 dark:text-amber-200"
                      }`}
                    >
                      {item.compliance_status}
                    </span>
                  </td>
                  <td className="px-4 py-3">
                    <span
                      className={`rounded-full px-2.5 py-1 text-xs font-medium ${
                        item.alteration_status === "not_altered"
                          ? "bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-200"
                          : item.alteration_status === "not_applicable"
                            ? "bg-blue-100 text-blue-700 dark:bg-blue-900/30 dark:text-blue-200"
                          : "bg-red-100 text-red-700 dark:bg-red-900/30 dark:text-red-200"
                      }`}
                    >
                      {item.alteration_status}
                    </span>
                  </td>
                  <td className="px-4 py-3">
                    <span
                      className={`rounded-full px-2.5 py-1 text-xs font-medium ${
                        item.replay_status === "baseline_reused"
                          ? "bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-200"
                          : item.replay_status === "legacy_incompatible"
                            ? "bg-amber-100 text-amber-700 dark:bg-amber-900/30 dark:text-amber-200"
                          : "bg-blue-100 text-blue-700 dark:bg-blue-900/30 dark:text-blue-200"
                      }`}
                    >
                      {item.replay_status}
                    </span>
                  </td>
                  <td className="px-4 py-3">{item.precision_level}</td>
                </tr>
              ))}
              {visibleItems.length === 0 && (
                <tr>
                  <td colSpan={13} className="px-4 py-8 text-center text-gray-500 dark:text-gray-400">
                    No decisions recorded yet.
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
