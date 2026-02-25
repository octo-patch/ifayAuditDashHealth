"use client";

import { useMemo, useState } from "react";
import { useRouter } from "next/navigation";
import { defaultTenantId } from "@/lib/ifayApi";

type Props = {
  tenantId: string;
  modelOptions: string[];
  selectedModelId?: string;
  selectedRiskTier?: string;
  selectedClinicalUnit?: string;
};

export default function AnalyticsBlueprintControls({
  tenantId,
  modelOptions,
  selectedModelId,
  selectedRiskTier,
  selectedClinicalUnit,
}: Props) {
  const router = useRouter();
  const [modelId, setModelId] = useState(selectedModelId ?? "");
  const [riskTier, setRiskTier] = useState(selectedRiskTier ?? "");
  const [clinicalUnit, setClinicalUnit] = useState(selectedClinicalUnit ?? "");
  const [windowDays, setWindowDays] = useState("90");
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState<string | null>(null);
  const [statusKind, setStatusKind] = useState<"success" | "error" | null>(null);

  const safeTenant = useMemo(() => tenantId || defaultTenantId, [tenantId]);

  function applyFilters() {
    const params = new URLSearchParams();
    if (modelId) params.set("model_id", modelId);
    if (riskTier) params.set("risk_tier", riskTier);
    if (clinicalUnit.trim()) params.set("clinical_unit", clinicalUnit.trim());
    const query = params.toString();
    router.push(query ? `/analytics?${query}` : "/analytics");
  }

  async function computeSnapshot() {
    setBusy(true);
    setStatus(null);
    setStatusKind(null);
    try {
      const response = await fetch("/api/analytics/blueprint/compute", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          tenant_id: safeTenant,
          model_id: modelId || undefined,
          risk_tier: riskTier || undefined,
          clinical_unit: clinicalUnit.trim() || undefined,
          window_days: Number(windowDays),
        }),
      });
      const data = await response.json().catch(() => null);
      if (!response.ok) {
        const message =
          typeof data === "object" && data && "error" in data
            ? String((data as { error: string }).error)
            : `Compute failed: ${response.status}`;
        throw new Error(message);
      }

      setStatus("Snapshot computed successfully.");
      setStatusKind("success");
      applyFilters();
      router.refresh();
    } catch (error) {
      setStatus(error instanceof Error ? error.message : "Failed to compute analytics snapshot.");
      setStatusKind("error");
    } finally {
      setBusy(false);
    }
  }

  async function exportSnapshot() {
    setBusy(true);
    setStatus(null);
    setStatusKind(null);
    try {
      const query = new URLSearchParams({ tenant_id: safeTenant });
      if (modelId) query.set("model_id", modelId);

      const res = await fetch(`/api/analytics/blueprint/export?${query.toString()}`, {
        method: "GET",
      });
      const response = await res.json().catch(() => null);
      if (!res.ok) {
        const message =
          typeof response === "object" && response && "error" in response
            ? String((response as { error: string }).error)
            : `Export failed: ${res.status}`;
        throw new Error(message);
      }

      const blob = new Blob([JSON.stringify(response, null, 2)], {
        type: "application/json",
      });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `analytics_blueprint_${response.snapshot.snapshot_id}.json`;
      a.click();
      URL.revokeObjectURL(url);
      setStatus("Export generated.");
      setStatusKind("success");
    } catch (error) {
      setStatus(error instanceof Error ? error.message : "Failed to export analytics snapshot.");
      setStatusKind("error");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="rounded-2xl border border-gray-200 bg-white p-4 dark:border-gray-800 dark:bg-white/[0.03]">
      <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-5">
        <label className="text-xs text-gray-600 dark:text-gray-300">
          Model Version
          <select
            value={modelId}
            onChange={(e) => setModelId(e.target.value)}
            className="mt-1 w-full rounded-lg border border-gray-300 bg-white px-2 py-1.5 text-sm dark:border-gray-700 dark:bg-gray-900"
          >
            <option value="">All models</option>
            {modelOptions.map((model) => (
              <option key={model} value={model}>
                {model}
              </option>
            ))}
          </select>
        </label>

        <label className="text-xs text-gray-600 dark:text-gray-300">
          Risk Tier
          <select
            value={riskTier}
            onChange={(e) => setRiskTier(e.target.value)}
            className="mt-1 w-full rounded-lg border border-gray-300 bg-white px-2 py-1.5 text-sm dark:border-gray-700 dark:bg-gray-900"
          >
            <option value="">All</option>
            <option value="low">Low</option>
            <option value="medium">Medium</option>
            <option value="high">High</option>
          </select>
        </label>

        <label className="text-xs text-gray-600 dark:text-gray-300">
          Clinical Unit
          <input
            value={clinicalUnit}
            onChange={(e) => setClinicalUnit(e.target.value)}
            placeholder="e.g. emergency"
            className="mt-1 w-full rounded-lg border border-gray-300 bg-white px-2 py-1.5 text-sm dark:border-gray-700 dark:bg-gray-900"
          />
        </label>

        <label className="text-xs text-gray-600 dark:text-gray-300">
          Window (days)
          <select
            value={windowDays}
            onChange={(e) => setWindowDays(e.target.value)}
            className="mt-1 w-full rounded-lg border border-gray-300 bg-white px-2 py-1.5 text-sm dark:border-gray-700 dark:bg-gray-900"
          >
            <option value="30">30</option>
            <option value="60">60</option>
            <option value="90">90</option>
            <option value="180">180</option>
          </select>
        </label>

        <div className="flex flex-wrap items-end gap-2">
          <button
            type="button"
            onClick={applyFilters}
            disabled={busy}
            className="rounded-lg border border-gray-300 px-3 py-2 text-sm font-medium text-gray-700 hover:bg-gray-100 disabled:opacity-50 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Apply Filters
          </button>
          <button
            type="button"
            onClick={computeSnapshot}
            disabled={busy}
            className="rounded-lg bg-brand-600 px-3 py-2 text-sm font-medium text-white hover:bg-brand-700 disabled:opacity-50"
          >
            {busy ? "Running…" : "Compute Snapshot"}
          </button>
          <button
            type="button"
            onClick={exportSnapshot}
            disabled={busy}
            className="rounded-lg border border-gray-300 px-3 py-2 text-sm font-medium text-gray-700 hover:bg-gray-100 disabled:opacity-50 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Export JSON
          </button>
        </div>
      </div>

      {status && (
        <p
          className={`mt-3 text-xs ${
            statusKind === "error"
              ? "text-red-600 dark:text-red-400"
              : "text-gray-600 dark:text-gray-300"
          }`}
        >
          {status}
        </p>
      )}
    </div>
  );
}
