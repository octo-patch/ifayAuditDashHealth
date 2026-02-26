import type { Metadata } from "next";
import HiddenPanelsManager from "@/components/platform/HiddenPanelsManager";
import { defaultTenantId, getHiddenPanels, getModels } from "@/lib/ifayApi";

export const metadata: Metadata = {
  title: "Hidden Panels | IFAY Platform",
  description: "Isolate models from normal audit views using named containers and reasons",
};

export default async function HiddenPanelsPage() {
  const [modelsResponse, panelsResponse] = await Promise.all([
    getModels(defaultTenantId).catch(() => ({ tenant_id: defaultTenantId, total: 0, items: [] })),
    getHiddenPanels(defaultTenantId).catch(() => ({ tenant_id: defaultTenantId, total: 0, items: [] })),
  ]);

  return (
    <main className="space-y-6">
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h1 className="text-xl font-semibold text-gray-900 dark:text-white">Hidden Panels</h1>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
          Build model isolation containers so selected models and their logs are excluded from normal audit/replay lists.
        </p>
      </div>

      <HiddenPanelsManager
        tenantId={defaultTenantId}
        models={modelsResponse.items}
        initialPanels={panelsResponse.items}
      />
    </main>
  );
}
