import type { Metadata } from "next";
import { revalidatePath } from "next/cache";
import CopyTextButton from "@/components/platform/CopyTextButton";
import {
  defaultTenantId,
  formatDateTime,
  getModelVersions,
  shortHash,
  updateModelRollout,
} from "@/lib/ifayApi";

export const metadata: Metadata = {
  title: "Model Versions | IFAY Platform",
  description: "Model lineage and version confidence",
};

type PageProps = {
  params: Promise<{ modelId: string }>;
};

export default async function ModelVersionsPage({ params }: PageProps) {
  const { modelId } = await params;
  const decodedModelId = decodeURIComponent(modelId);

  async function updateRolloutAction(formData: FormData) {
    "use server";

    const stage = String(formData.get("rollout_stage") || "canary") as
      | "shadow"
      | "canary"
      | "full_cutover";
    const canary = Number(formData.get("canary_percentage") || "10");
    const rollbackEnabled = formData.get("rollback_enabled") === "on";

    await updateModelRollout(decodedModelId, {
      tenant_id: defaultTenantId,
      rollout_stage: stage,
      canary_percentage: Number.isFinite(canary) ? Math.min(Math.max(canary, 0), 100) : 10,
      rollback_enabled: rollbackEnabled,
    });

    revalidatePath(`/models/${encodeURIComponent(decodedModelId)}`);
    revalidatePath("/models");
  }

  let data: Awaited<ReturnType<typeof getModelVersions>> | null = null;
  let errorMessage: string | null = null;

  try {
    data = await getModelVersions(defaultTenantId, decodedModelId);
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "Failed to load model versions";
  }

  if (errorMessage) {
    return (
      <div className="rounded-2xl border border-red-200 bg-red-50 p-5 text-red-700 dark:border-red-800/40 dark:bg-red-900/20 dark:text-red-200">
        <h1 className="text-lg font-semibold">Model versions unavailable</h1>
        <p className="mt-2 text-sm">{errorMessage}</p>
      </div>
    );
  }

  if (!data) {
    return null;
  }

  return (
    <div className="space-y-6">
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h1 className="text-xl font-semibold text-gray-800 dark:text-white/90">
          {data.model_name || "Model"} · Versions
        </h1>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
          Model ID {shortHash(data.model_id, 10)} · tenant {data.tenant_id}
        </p>
        <div className="mt-2">
          <CopyTextButton text={data.model_id} label="Copy Model ID" />
        </div>
      </div>

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <div className="rounded-2xl border border-gray-200 bg-white p-4 dark:border-gray-800 dark:bg-white/[0.03]">
          <p className="text-xs text-gray-500 dark:text-gray-400">Total Versions</p>
          <p className="mt-2 text-2xl font-semibold text-gray-900 dark:text-white">{data.versions.length}</p>
        </div>
        <div className="rounded-2xl border border-gray-200 bg-white p-4 dark:border-gray-800 dark:bg-white/[0.03]">
          <p className="text-xs text-gray-500 dark:text-gray-400">Active Version</p>
          <p className="mt-2 text-sm font-semibold text-green-600 dark:text-green-300">
            {data.versions.find((v) => v.status === "active") ? "Available" : "Not set"}
          </p>
        </div>
        <div className="rounded-2xl border border-gray-200 bg-white p-4 dark:border-gray-800 dark:bg-white/[0.03]">
          <p className="text-xs text-gray-500 dark:text-gray-400">Execution Environment</p>
          <p className="mt-2 text-sm font-medium text-gray-900 dark:text-white">
            {data.versions[0]?.runtime_target ?? "internal_ifay"}
          </p>
        </div>
        <div className="rounded-2xl border border-gray-200 bg-white p-4 dark:border-gray-800 dark:bg-white/[0.03]">
          <p className="text-xs text-gray-500 dark:text-gray-400">Hash Visibility</p>
          <p className="mt-2 text-sm font-medium text-gray-900 dark:text-white">Enabled</p>
        </div>
      </div>

      {data.versions[0]?.execution_mode === "external" && (
        <form
          action={updateRolloutAction}
          className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]"
        >
          <h2 className="text-base font-semibold text-gray-900 dark:text-white">Runtime Rollout Controls</h2>
          <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
            Safe rollout path: shadow → canary → full cutover, with rollback fallback control.
          </p>
          <div className="mt-4 grid gap-3 md:grid-cols-3">
            <label className="space-y-1">
              <span className="text-xs text-gray-500 dark:text-gray-400">Rollout Stage</span>
              <select
                name="rollout_stage"
                defaultValue={data.versions[0].rollout_stage}
                className="w-full rounded-xl border border-gray-300 bg-white px-3 py-2 text-sm dark:border-gray-700 dark:bg-gray-900"
              >
                <option value="shadow">shadow</option>
                <option value="canary">canary</option>
                <option value="full_cutover">full_cutover</option>
              </select>
            </label>
            <label className="space-y-1">
              <span className="text-xs text-gray-500 dark:text-gray-400">Canary %</span>
              <input
                name="canary_percentage"
                type="number"
                min={0}
                max={100}
                defaultValue={data.versions[0].canary_percentage}
                className="w-full rounded-xl border border-gray-300 bg-white px-3 py-2 text-sm dark:border-gray-700 dark:bg-gray-900"
              />
            </label>
            <label className="flex items-center gap-2 pt-6 text-sm text-gray-700 dark:text-gray-300">
              <input
                name="rollback_enabled"
                type="checkbox"
                defaultChecked={data.versions[0].rollback_enabled}
              />
              Enable rollback fallback
            </label>
          </div>
          <button
            type="submit"
            className="mt-4 rounded-xl bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700"
          >
            Save Rollout Policy
          </button>
        </form>
      )}

      <div className="overflow-hidden rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-white/[0.03]">
        <div className="overflow-x-auto">
          <table className="min-w-full text-sm">
            <thead className="bg-gray-50 dark:bg-gray-900/30">
              <tr className="text-left text-gray-600 dark:text-gray-300">
                <th className="px-4 py-3 font-medium">Version Hash</th>
                <th className="px-4 py-3 font-medium">Source</th>
                <th className="px-4 py-3 font-medium">Runtime</th>
                <th className="px-4 py-3 font-medium">Rollout</th>
                <th className="px-4 py-3 font-medium">Registered</th>
                <th className="px-4 py-3 font-medium">Precision</th>
                <th className="px-4 py-3 font-medium">Status</th>
                <th className="px-4 py-3 font-medium">Snapshot</th>
              </tr>
            </thead>
            <tbody>
              {data.versions.map((version) => (
                <tr key={version.model_id} className="border-t border-gray-200 dark:border-gray-800">
                  <td className="px-4 py-3 font-mono text-xs">
                    <div className="flex items-center gap-2">
                      <span>{shortHash(version.model_hash, 10)}</span>
                      <CopyTextButton text={version.model_hash} />
                    </div>
                  </td>
                  <td className="px-4 py-3">{version.source}</td>
                  <td className="px-4 py-3 text-xs">
                    {version.execution_mode} · {version.runtime_target}
                  </td>
                  <td className="px-4 py-3 text-xs">
                    {version.rollout_stage}
                    {version.rollout_stage === "canary" ? ` (${version.canary_percentage}%)` : ""}
                    {version.rollback_enabled ? " · rollback on" : " · rollback off"}
                  </td>
                  <td className="px-4 py-3">{formatDateTime(version.registered_at_ms)}</td>
                  <td className="px-4 py-3">{version.numeric_precision_digits}</td>
                  <td className="px-4 py-3">
                    <span
                      className={`rounded-full px-2.5 py-1 text-xs font-medium ${
                        version.status === "active"
                          ? "bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-200"
                          : "bg-gray-100 text-gray-700 dark:bg-gray-800 dark:text-gray-200"
                      }`}
                    >
                      {version.status}
                    </span>
                  </td>
                  <td className="px-4 py-3 text-xs text-gray-500 dark:text-gray-400">{version.snapshot_path}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
