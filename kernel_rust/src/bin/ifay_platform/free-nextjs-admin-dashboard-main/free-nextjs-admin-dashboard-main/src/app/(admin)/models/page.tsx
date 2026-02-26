import type { Metadata } from "next";
import Link from "next/link";
import CopyTextButton from "@/components/platform/CopyTextButton";
import {
  defaultTenantId,
  formatDateTime,
  getHiddenPanels,
  getModels,
  shortHash,
} from "@/lib/ifayApi";

export const metadata: Metadata = {
  title: "Models | IFAY Platform",
  description: "Model registry and active version status",
};

export default async function ModelsPage() {
  let data: Awaited<ReturnType<typeof getModels>> | null = null;
  let errorMessage: string | null = null;

  try {
    data = await getModels(defaultTenantId);
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "Failed to load models";
  }

  if (errorMessage) {
    return (
      <div className="rounded-2xl border border-red-200 bg-red-50 p-5 text-red-700 dark:border-red-800/40 dark:bg-red-900/20 dark:text-red-200">
        <h1 className="text-lg font-semibold">Models unavailable</h1>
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
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-xl font-semibold text-gray-800 dark:text-white/90">Models</h1>
            <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
              Tenant {defaultTenantId} · immutable model versions with execution visibility
            </p>
          </div>
        </div>
        <div className="mt-3 flex flex-wrap gap-2 text-xs font-medium">
          <span className="rounded-full bg-green-100 px-3 py-1 text-green-700 dark:bg-green-900/30 dark:text-green-200">
            Immutable Versions
          </span>
          <span className="rounded-full bg-brand-100 px-3 py-1 text-brand-700 dark:bg-brand-900/30 dark:text-brand-200">
            Hash Fingerprints Visible
          </span>
        </div>
      </div>

      <div className="overflow-hidden rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-white/[0.03]">
        <div className="overflow-x-auto">
          <table className="min-w-full text-sm">
            <thead className="bg-gray-50 dark:bg-gray-900/30">
              <tr className="text-left text-gray-600 dark:text-gray-300">
                <th className="px-4 py-3 font-medium">Model Name</th>
                <th className="px-4 py-3 font-medium">Model ID</th>
                <th className="px-4 py-3 font-medium">Version Hash</th>
                <th className="px-4 py-3 font-medium">Status</th>
                <th className="px-4 py-3 font-medium">Deploy Date</th>
                <th className="px-4 py-3 font-medium">Exec Count</th>
                <th className="px-4 py-3 font-medium">Runtime</th>
                <th className="px-4 py-3 font-medium">Rollout</th>
              </tr>
            </thead>
            <tbody>
              {visibleItems.map((item) => (
                <tr key={item.model_id} className="border-t border-gray-200 dark:border-gray-800">
                  <td className="px-4 py-3">
                    <Link
                      href={`/models/${encodeURIComponent(item.model_id)}`}
                      className="font-medium text-brand-600 hover:underline dark:text-brand-400"
                    >
                      {item.model_name || "Unlabeled Model"}
                    </Link>
                  </td>
                  <td className="px-4 py-3 font-mono text-xs">
                    <div className="flex items-center gap-2">
                      <span>{shortHash(item.model_id, 8)}</span>
                      <CopyTextButton text={item.model_id} />
                    </div>
                  </td>
                  <td className="px-4 py-3 font-mono text-xs">
                    <div className="flex items-center gap-2">
                      <span>{shortHash(item.model_hash, 8)}</span>
                      <CopyTextButton text={item.model_hash} />
                    </div>
                  </td>
                  <td className="px-4 py-3">
                    <span
                      className={`rounded-full px-2.5 py-1 text-xs font-medium ${
                        item.status === "active"
                          ? "bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-200"
                          : "bg-gray-100 text-gray-700 dark:bg-gray-800 dark:text-gray-200"
                      }`}
                    >
                      {item.status}
                    </span>
                  </td>
                  <td className="px-4 py-3">{formatDateTime(item.registered_at_ms)}</td>
                  <td className="px-4 py-3">{item.execution_count}</td>
                  <td className="px-4 py-3 text-xs">
                    {item.execution_mode} · {item.runtime_target}
                  </td>
                  <td className="px-4 py-3 text-xs">
                    {item.rollout_stage}
                    {item.rollout_stage === "canary" ? ` (${item.canary_percentage}%)` : ""}
                    {item.rollback_enabled ? " · rollback on" : " · rollback off"}
                  </td>
                </tr>
              ))}
              {visibleItems.length === 0 && (
                <tr>
                  <td colSpan={8} className="px-4 py-8 text-center text-gray-500 dark:text-gray-400">
                    No models found for this tenant.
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
