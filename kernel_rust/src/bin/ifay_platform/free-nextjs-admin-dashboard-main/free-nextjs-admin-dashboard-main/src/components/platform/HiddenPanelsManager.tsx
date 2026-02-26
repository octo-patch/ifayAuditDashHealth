"use client";

import { useCallback, useMemo, useState } from "react";
import {
  createHiddenPanel,
  deleteHiddenPanel,
  formatDateTime,
  getAudit,
  getDecisions,
  getReplay,
  type AuditResponse,
  type DecisionListItem,
  type HiddenPanelRecord,
  type ModelListItem,
  type ReplayResponse,
  updateHiddenPanel,
} from "@/lib/ifayApi";

/* ────────────────────────── helpers ────────────────────────── */

function toggleModel(list: string[], modelId: string): string[] {
  return list.includes(modelId)
    ? list.filter((v) => v !== modelId)
    : [...list, modelId];
}

function badge(label: string, ok: string, warn: string, value: string) {
  const isOk = value === ok;
  const isWarn = value === warn;
  return (
    <span
      className={`inline-block rounded-full px-2 py-0.5 text-xs font-medium ${
        isOk
          ? "bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-200"
          : isWarn
            ? "bg-amber-100 text-amber-700 dark:bg-amber-900/30 dark:text-amber-200"
            : "bg-red-100 text-red-700 dark:bg-red-900/30 dark:text-red-200"
      }`}
    >
      {label}
    </span>
  );
}

/* ────────────────────────── types ──────────────────────────── */

type Props = {
  tenantId: string;
  models: ModelListItem[];
  initialPanels: HiddenPanelRecord[];
};

type ContainerTab = "models" | "decisions" | "audit" | "replay";

/* ════════════════════════════════════════════════════════════ */
/*  Root component                                              */
/* ════════════════════════════════════════════════════════════ */

export default function HiddenPanelsManager({ tenantId, models, initialPanels }: Props) {
  const [panels, setPanels] = useState<HiddenPanelRecord[]>(initialPanels);
  const [showCreate, setShowCreate] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [expandedPanelId, setExpandedPanelId] = useState<string | null>(null);

  /* create form fields */
  const [name, setName] = useState("");
  const [reason, setReason] = useState("");
  const [selectedModelIds, setSelectedModelIds] = useState<string[]>([]);

  const hiddenModelCount = useMemo(
    () => new Set(panels.flatMap((p) => p.model_ids)).size,
    [panels],
  );

  /* ── CRUD ────────────────────────────────────────────────── */

  async function onCreatePanel() {
    if (!name.trim()) return;
    setError(null);
    setBusy(true);
    try {
      const res = await createHiddenPanel({ tenant_id: tenantId, name, reason, model_ids: selectedModelIds });
      setPanels((prev) => [res.panel, ...prev]);
      setName("");
      setReason("");
      setSelectedModelIds([]);
      setShowCreate(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to create container");
    } finally {
      setBusy(false);
    }
  }

  async function onDeletePanel(panelId: string) {
    setError(null);
    setBusy(true);
    try {
      await deleteHiddenPanel(panelId, tenantId);
      setPanels((prev) => prev.filter((p) => p.panel_id !== panelId));
      if (expandedPanelId === panelId) setExpandedPanelId(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to delete container");
    } finally {
      setBusy(false);
    }
  }

  async function onUpdatePanel(panelId: string, nextName: string, nextReason: string, nextModelIds: string[]) {
    setError(null);
    setBusy(true);
    try {
      const res = await updateHiddenPanel(panelId, { tenant_id: tenantId, name: nextName, reason: nextReason, model_ids: nextModelIds });
      setPanels((prev) => prev.map((p) => (p.panel_id === panelId ? res.panel : p)));
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to update container");
    } finally {
      setBusy(false);
    }
  }

  /* ── Render ──────────────────────────────────────────────── */

  return (
    <div className="space-y-4">
      {/* summary bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <span className="text-sm text-gray-500 dark:text-gray-400">
          {panels.length} container{panels.length !== 1 && "s"} · {hiddenModelCount} hidden model{hiddenModelCount !== 1 && "s"}
        </span>
        <button
          type="button"
          onClick={() => setShowCreate((v) => !v)}
          className="rounded-xl bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700"
        >
          {showCreate ? "Cancel" : "+ New Container"}
        </button>
      </div>

      {/* create form (collapsed by default) */}
      {showCreate && (
        <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
          <h2 className="text-base font-semibold text-gray-900 dark:text-white">New Container</h2>
          <div className="mt-3 grid gap-3 md:grid-cols-2">
            <label className="block text-sm">
              <span className="mb-1 block text-gray-600 dark:text-gray-300">Name</span>
              <input value={name} onChange={(e) => setName(e.target.value)} placeholder="demo models" className="w-full rounded-xl border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900" />
            </label>
            <label className="block text-sm">
              <span className="mb-1 block text-gray-600 dark:text-gray-300">Reason</span>
              <input value={reason} onChange={(e) => setReason(e.target.value)} placeholder="Exclude demo models from clinical audit" className="w-full rounded-xl border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900" />
            </label>
          </div>
          <div className="mt-3 rounded-xl border border-gray-200 p-3 dark:border-gray-800">
            <p className="mb-2 text-xs font-medium text-gray-600 dark:text-gray-300">Select models</p>
            <div className="grid gap-2 md:grid-cols-2">
              {models.map((m) => (
                <label key={m.model_id} className="flex items-center gap-2 text-sm text-gray-700 dark:text-gray-300">
                  <input type="checkbox" checked={selectedModelIds.includes(m.model_id)} onChange={() => setSelectedModelIds((p) => toggleModel(p, m.model_id))} />
                  <span>{m.model_name || "Unlabeled"}</span>
                  <span className="text-xs text-gray-400">({m.model_id.slice(0, 10)}…)</span>
                </label>
              ))}
              {models.length === 0 && <p className="text-xs text-gray-400">No models registered.</p>}
            </div>
          </div>
          <button type="button" disabled={busy || !name.trim()} onClick={() => void onCreatePanel()} className="mt-3 rounded-xl bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700 disabled:opacity-60">
            {busy ? "Creating…" : "Create"}
          </button>
        </div>
      )}

      {/* error */}
      {error && (
        <div className="rounded-xl border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700 dark:border-red-800/40 dark:bg-red-900/20 dark:text-red-200">
          {error}
        </div>
      )}

      {/* container list */}
      {panels.length === 0 && !showCreate && (
        <p className="py-8 text-center text-sm text-gray-400 dark:text-gray-500">No hidden-panel containers yet. Click &quot;+ New Container&quot; to create one.</p>
      )}

      <div className="space-y-3">
        {panels.map((panel) => (
          <ContainerCard
            key={panel.panel_id}
            tenantId={tenantId}
            panel={panel}
            allModels={models}
            busy={busy}
            expanded={expandedPanelId === panel.panel_id}
            onToggleExpand={() => setExpandedPanelId((prev) => (prev === panel.panel_id ? null : panel.panel_id))}
            onUpdate={onUpdatePanel}
            onDelete={onDeletePanel}
          />
        ))}
      </div>
    </div>
  );
}

/* ════════════════════════════════════════════════════════════ */
/*  Container card (collapsible, with tabs)                     */
/* ════════════════════════════════════════════════════════════ */

function ContainerCard({
  tenantId,
  panel,
  allModels,
  busy,
  expanded,
  onToggleExpand,
  onUpdate,
  onDelete,
}: {
  tenantId: string;
  panel: HiddenPanelRecord;
  allModels: ModelListItem[];
  busy: boolean;
  expanded: boolean;
  onToggleExpand: () => void;
  onUpdate: (panelId: string, name: string, reason: string, modelIds: string[]) => Promise<void>;
  onDelete: (panelId: string) => Promise<void>;
}) {
  const [tab, setTab] = useState<ContainerTab>("models");

  const panelModels = useMemo(
    () => allModels.filter((m) => panel.model_ids.includes(m.model_id)),
    [allModels, panel.model_ids],
  );

  const tabs: { key: ContainerTab; label: string }[] = [
    { key: "models", label: `Models (${panel.model_ids.length})` },
    { key: "decisions", label: "Decisions" },
    { key: "audit", label: "Audit" },
    { key: "replay", label: "Replay" },
  ];

  return (
    <div className="rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-white/[0.03]">
      {/* header row — always visible */}
      <button
        type="button"
        onClick={onToggleExpand}
        className="flex w-full items-center gap-3 px-5 py-4 text-left"
      >
        <svg className={`h-4 w-4 shrink-0 text-gray-400 transition-transform ${expanded ? "rotate-90" : ""}`} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2"><path d="M9 5l7 7-7 7" /></svg>
        <div className="min-w-0 flex-1">
          <span className="font-semibold text-gray-900 dark:text-white">{panel.name}</span>
          <span className="ml-3 text-xs text-gray-400">{panel.model_ids.length} model{panel.model_ids.length !== 1 && "s"}</span>
        </div>
        <span className="hidden text-xs text-gray-400 sm:block">{panel.reason}</span>
      </button>

      {/* expanded body */}
      {expanded && (
        <div className="border-t border-gray-200 dark:border-gray-800">
          {/* tabs */}
          <div className="flex gap-0 overflow-x-auto border-b border-gray-200 dark:border-gray-800">
            {tabs.map((t) => (
              <button
                key={t.key}
                type="button"
                onClick={() => setTab(t.key)}
                className={`whitespace-nowrap px-5 py-2.5 text-sm font-medium transition-colors ${
                  tab === t.key
                    ? "border-b-2 border-brand-600 text-brand-600 dark:text-brand-400"
                    : "text-gray-500 hover:text-gray-700 dark:text-gray-400 dark:hover:text-gray-200"
                }`}
              >
                {t.label}
              </button>
            ))}
          </div>

          <div className="p-5">
            {tab === "models" && (
              <ModelsTab panel={panel} panelModels={panelModels} allModels={allModels} busy={busy} onUpdate={onUpdate} onDelete={onDelete} />
            )}
            {tab === "decisions" && (
              <DecisionsTab tenantId={tenantId} modelIds={panel.model_ids} />
            )}
            {tab === "audit" && (
              <AuditTab tenantId={tenantId} modelIds={panel.model_ids} />
            )}
            {tab === "replay" && (
              <ReplayTab tenantId={tenantId} modelIds={panel.model_ids} />
            )}
          </div>
        </div>
      )}
    </div>
  );
}

/* ════════════════════════════════════════════════════════════ */
/*  Models tab — edit, rename, remove models, delete container  */
/* ════════════════════════════════════════════════════════════ */

function ModelsTab({
  panel,
  panelModels,
  allModels,
  busy,
  onUpdate,
  onDelete,
}: {
  panel: HiddenPanelRecord;
  panelModels: ModelListItem[];
  allModels: ModelListItem[];
  busy: boolean;
  onUpdate: (panelId: string, name: string, reason: string, modelIds: string[]) => Promise<void>;
  onDelete: (panelId: string) => Promise<void>;
}) {
  const [editing, setEditing] = useState(false);
  const [editName, setEditName] = useState(panel.name);
  const [editReason, setEditReason] = useState(panel.reason);
  const [editModelIds, setEditModelIds] = useState<string[]>(panel.model_ids);
  const [showAddModel, setShowAddModel] = useState(false);

  function resetEdit() {
    setEditName(panel.name);
    setEditReason(panel.reason);
    setEditModelIds(panel.model_ids);
    setEditing(false);
    setShowAddModel(false);
  }

  async function saveEdit() {
    await onUpdate(panel.panel_id, editName, editReason, editModelIds);
    setEditing(false);
    setShowAddModel(false);
  }

  function removeModel(modelId: string) {
    setEditModelIds((prev) => prev.filter((id) => id !== modelId));
    if (!editing) setEditing(true);
  }

  function removeAllModels() {
    setEditModelIds([]);
    if (!editing) setEditing(true);
  }

  const modelsNotInPanel = allModels.filter((m) => !editModelIds.includes(m.model_id));
  const displayModels = allModels.filter((m) => (editing ? editModelIds : panel.model_ids).includes(m.model_id));

  return (
    <div className="space-y-4">
      {/* container metadata */}
      {editing ? (
        <div className="grid gap-3 md:grid-cols-2">
          <label className="block text-sm">
            <span className="mb-1 block text-gray-600 dark:text-gray-300">Container name</span>
            <input value={editName} onChange={(e) => setEditName(e.target.value)} className="w-full rounded-xl border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900" />
          </label>
          <label className="block text-sm">
            <span className="mb-1 block text-gray-600 dark:text-gray-300">Reason</span>
            <input value={editReason} onChange={(e) => setEditReason(e.target.value)} className="w-full rounded-xl border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900" />
          </label>
        </div>
      ) : (
        <div className="flex items-center gap-3 text-sm text-gray-600 dark:text-gray-300">
          <span className="font-medium text-gray-800 dark:text-gray-100">{panel.name}</span>
          <span className="text-gray-400">—</span>
          <span className="italic">{panel.reason || "No reason"}</span>
          <span className="text-xs text-gray-400">Created {formatDateTime(panel.created_at_ms)}</span>
        </div>
      )}

      {/* model table */}
      {displayModels.length > 0 ? (
        <div className="overflow-hidden rounded-xl border border-gray-200 dark:border-gray-800">
          <table className="w-full text-sm">
            <thead className="bg-gray-50 dark:bg-gray-900/30">
              <tr className="text-left text-xs text-gray-500 dark:text-gray-400">
                <th className="px-4 py-2 font-medium">Model Name</th>
                <th className="px-4 py-2 font-medium">Model ID</th>
                <th className="px-4 py-2 font-medium">Status</th>
                <th className="px-4 py-2 font-medium">Executions</th>
                <th className="px-4 py-2 font-medium">Runtime</th>
                <th className="px-4 py-2 font-medium" />
              </tr>
            </thead>
            <tbody>
              {displayModels.map((m) => (
                <tr key={m.model_id} className="border-t border-gray-200 dark:border-gray-800">
                  <td className="px-4 py-2 font-medium text-gray-800 dark:text-gray-100">{m.model_name || "Unlabeled"}</td>
                  <td className="px-4 py-2 font-mono text-xs text-gray-500">{m.model_id.slice(0, 16)}…</td>
                  <td className="px-4 py-2">{badge(m.status, "active", "shadow", m.status)}</td>
                  <td className="px-4 py-2 text-gray-600 dark:text-gray-300">{m.execution_count}</td>
                  <td className="px-4 py-2 text-xs text-gray-500">{m.execution_mode} · {m.runtime_target}</td>
                  <td className="px-4 py-2 text-right">
                    <button type="button" onClick={() => removeModel(m.model_id)} className="text-xs text-red-500 hover:text-red-700">✕ Remove</button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <p className="py-4 text-center text-sm text-gray-400">No models in this container.</p>
      )}

      {/* add model picker */}
      {showAddModel && modelsNotInPanel.length > 0 && (
        <div className="rounded-xl border border-gray-200 p-3 dark:border-gray-800">
          <p className="mb-2 text-xs font-medium text-gray-600 dark:text-gray-300">Add models</p>
          <div className="grid gap-2 md:grid-cols-2">
            {modelsNotInPanel.map((m) => (
              <button key={m.model_id} type="button" onClick={() => { setEditModelIds((p) => [...p, m.model_id]); if (!editing) setEditing(true); }} className="flex items-center gap-2 rounded-lg border border-gray-200 px-3 py-1.5 text-left text-sm text-gray-700 hover:bg-gray-50 dark:border-gray-700 dark:text-gray-300 dark:hover:bg-gray-800">
                <span className="text-green-500">+</span>
                <span>{m.model_name || "Unlabeled"}</span>
                <span className="text-xs text-gray-400">({m.model_id.slice(0, 10)}…)</span>
              </button>
            ))}
          </div>
        </div>
      )}

      {/* action bar */}
      <div className="flex flex-wrap gap-2">
        {!editing ? (
          <>
            <button type="button" onClick={() => { setEditing(true); setEditName(panel.name); setEditReason(panel.reason); setEditModelIds(panel.model_ids); }} className="rounded-lg border border-gray-300 px-3 py-1.5 text-xs font-medium text-gray-700 hover:bg-gray-50 dark:border-gray-700 dark:text-gray-300 dark:hover:bg-gray-800">
              Edit Container
            </button>
            <button type="button" disabled={busy} onClick={() => void onDelete(panel.panel_id)} className="rounded-lg border border-red-300 px-3 py-1.5 text-xs font-medium text-red-700 hover:bg-red-50 dark:border-red-900/40 dark:text-red-300 dark:hover:bg-red-900/20 disabled:opacity-60">
              Delete Container
            </button>
          </>
        ) : (
          <>
            <button type="button" disabled={busy} onClick={() => void saveEdit()} className="rounded-lg bg-brand-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-brand-700 disabled:opacity-60">
              {busy ? "Saving…" : "Save Changes"}
            </button>
            <button type="button" onClick={() => setShowAddModel((v) => !v)} className="rounded-lg border border-gray-300 px-3 py-1.5 text-xs font-medium text-gray-700 hover:bg-gray-50 dark:border-gray-700 dark:text-gray-300 dark:hover:bg-gray-800">
              {showAddModel ? "Hide Add" : "+ Add Model"}
            </button>
            <button type="button" onClick={removeAllModels} disabled={editModelIds.length === 0} className="rounded-lg border border-amber-300 px-3 py-1.5 text-xs font-medium text-amber-700 hover:bg-amber-50 dark:border-amber-900/40 dark:text-amber-300 dark:hover:bg-amber-900/20 disabled:opacity-60">
              Remove All Models
            </button>
            <button type="button" onClick={resetEdit} className="rounded-lg border border-gray-300 px-3 py-1.5 text-xs font-medium text-gray-500 hover:bg-gray-50 dark:border-gray-700 dark:text-gray-400 dark:hover:bg-gray-800">
              Cancel
            </button>
          </>
        )}
      </div>
    </div>
  );
}

/* ════════════════════════════════════════════════════════════ */
/*  Decisions tab — fractal audit (scoped decisions list)       */
/* ════════════════════════════════════════════════════════════ */

function DecisionsTab({ tenantId, modelIds }: { tenantId: string; modelIds: string[] }) {
  const [items, setItems] = useState<DecisionListItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const all: DecisionListItem[] = [];
      for (const modelId of modelIds) {
        const res = await getDecisions(tenantId, { modelId, limit: 100 });
        all.push(...res.items);
      }
      all.sort((a, b) => b.timestamp_ms - a.timestamp_ms);
      setItems(all);
      setLoaded(true);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load decisions");
    } finally {
      setLoading(false);
    }
  }, [tenantId, modelIds]);

  if (!loaded && !loading) {
    return (
      <div className="py-6 text-center">
        <button type="button" onClick={() => void load()} className="rounded-xl bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700">
          Load Decisions
        </button>
        <p className="mt-2 text-xs text-gray-400">Fetches decisions for {modelIds.length} model{modelIds.length !== 1 && "s"} in this container.</p>
      </div>
    );
  }

  if (loading) return <p className="py-6 text-center text-sm text-gray-400">Loading decisions…</p>;
  if (error) return <p className="py-4 text-sm text-red-600">{error}</p>;

  return (
    <div>
      <div className="mb-3 flex items-center justify-between">
        <span className="text-sm text-gray-500 dark:text-gray-400">{items.length} decision{items.length !== 1 && "s"}</span>
        <button type="button" onClick={() => void load()} className="text-xs text-brand-600 hover:underline">Refresh</button>
      </div>
      {items.length === 0 ? (
        <p className="py-4 text-center text-sm text-gray-400">No decisions recorded for these models.</p>
      ) : (
        <div className="overflow-x-auto rounded-xl border border-gray-200 dark:border-gray-800">
          <table className="min-w-full text-sm">
            <thead className="bg-gray-50 dark:bg-gray-900/30">
              <tr className="text-left text-xs text-gray-500 dark:text-gray-400">
                <th className="px-3 py-2 font-medium">Decision ID</th>
                <th className="px-3 py-2 font-medium">Model</th>
                <th className="px-3 py-2 font-medium">Timestamp</th>
                <th className="px-3 py-2 font-medium">Output</th>
                <th className="px-3 py-2 font-medium">Compliance</th>
                <th className="px-3 py-2 font-medium">Alteration</th>
                <th className="px-3 py-2 font-medium">Replay</th>
              </tr>
            </thead>
            <tbody>
              {items.map((d) => (
                <tr key={d.decision_id} className="border-t border-gray-200 dark:border-gray-800">
                  <td className="px-3 py-2 font-mono text-xs text-brand-600 dark:text-brand-400">{d.decision_id}</td>
                  <td className="px-3 py-2 font-mono text-xs text-gray-500">{d.model_id.slice(0, 12)}…</td>
                  <td className="px-3 py-2 text-xs">{formatDateTime(d.timestamp_ms)}</td>
                  <td className="px-3 py-2">{d.output_score.toFixed(4)}</td>
                  <td className="px-3 py-2">{badge(d.compliance_status, "compliant", "pending", d.compliance_status)}</td>
                  <td className="px-3 py-2">{badge(d.alteration_status, "not_altered", "not_applicable", d.alteration_status)}</td>
                  <td className="px-3 py-2">{badge(d.replay_status, "baseline_reused", "legacy_incompatible", d.replay_status)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}

/* ════════════════════════════════════════════════════════════ */
/*  Audit tab — select a decision then show full audit record   */
/* ════════════════════════════════════════════════════════════ */

function AuditTab({ tenantId, modelIds }: { tenantId: string; modelIds: string[] }) {
  const [decisions, setDecisions] = useState<DecisionListItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [selectedDecisionId, setSelectedDecisionId] = useState<string | null>(null);
  const [audit, setAudit] = useState<AuditResponse | null>(null);
  const [auditLoading, setAuditLoading] = useState(false);
  const [auditError, setAuditError] = useState<string | null>(null);

  const loadDecisions = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const all: DecisionListItem[] = [];
      for (const modelId of modelIds) {
        const res = await getDecisions(tenantId, { modelId, limit: 100 });
        all.push(...res.items);
      }
      all.sort((a, b) => b.timestamp_ms - a.timestamp_ms);
      setDecisions(all);
      setLoaded(true);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load decisions");
    } finally {
      setLoading(false);
    }
  }, [tenantId, modelIds]);

  async function loadAudit(decisionId: string) {
    setSelectedDecisionId(decisionId);
    setAuditLoading(true);
    setAuditError(null);
    setAudit(null);
    try {
      const res = await getAudit(tenantId, decisionId);
      setAudit(res);
    } catch (err) {
      setAuditError(err instanceof Error ? err.message : "Failed to load audit");
    } finally {
      setAuditLoading(false);
    }
  }

  if (!loaded && !loading) {
    return (
      <div className="py-6 text-center">
        <button type="button" onClick={() => void loadDecisions()} className="rounded-xl bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700">
          Load Audit Data
        </button>
      </div>
    );
  }

  if (loading) return <p className="py-6 text-center text-sm text-gray-400">Loading…</p>;
  if (error) return <p className="py-4 text-sm text-red-600">{error}</p>;

  return (
    <div className="space-y-4">
      {/* decision selector */}
      <div>
        <p className="mb-2 text-xs font-medium text-gray-600 dark:text-gray-300">Select a decision to audit</p>
        <div className="max-h-48 space-y-1 overflow-y-auto">
          {decisions.map((d) => (
            <button
              key={d.decision_id}
              type="button"
              onClick={() => void loadAudit(d.decision_id)}
              className={`flex w-full items-center justify-between rounded-lg px-3 py-2 text-left text-sm transition-colors ${
                selectedDecisionId === d.decision_id
                  ? "bg-brand-50 text-brand-700 dark:bg-brand-900/20 dark:text-brand-300"
                  : "text-gray-700 hover:bg-gray-50 dark:text-gray-300 dark:hover:bg-gray-800"
              }`}
            >
              <span className="font-mono text-xs">{d.decision_id}</span>
              <span className="text-xs text-gray-400">{formatDateTime(d.timestamp_ms)}</span>
            </button>
          ))}
          {decisions.length === 0 && <p className="text-sm text-gray-400">No decisions found.</p>}
        </div>
      </div>

      {/* audit detail */}
      {auditLoading && <p className="text-sm text-gray-400">Loading audit…</p>}
      {auditError && <p className="text-sm text-red-600">{auditError}</p>}
      {audit && (
        <div className="space-y-3">
          <h3 className="text-sm font-semibold text-gray-800 dark:text-gray-100">Audit — {audit.decision_id}</h3>
          <div className="grid gap-3 md:grid-cols-3">
            <AuditMeta label="Model ID" value={audit.model_id.slice(0, 20) + "…"} />
            <AuditMeta label="Model Hash" value={audit.model_hash.slice(0, 20) + "…"} />
            <AuditMeta label="Trace ID" value={String(audit.trace_id)} />
            <AuditMeta label="Output Score" value={audit.output_score.toFixed(6)} />
            <AuditMeta label="Compliance" value={audit.compliance_status} />
            <AuditMeta label="Consent" value={audit.consent_status} />
            <AuditMeta label="Triggered By" value={audit.triggered_by} />
            <AuditMeta label="Was Altered" value={audit.was_altered ? "Yes" : "No"} />
            <AuditMeta label="Events" value={String(audit.temporal_event_count)} />
            <AuditMeta label="Fingerprint" value={audit.output_fingerprint.slice(0, 20) + "…"} />
            <AuditMeta label="Decision Hash" value={audit.decision_record_hash.slice(0, 20) + "…"} />
            <AuditMeta label="Runtime" value={`${audit.runtime_evidence.execution_mode} · ${audit.runtime_evidence.runtime_target}`} />
          </div>

          {/* integrity */}
          <div className="rounded-xl border border-gray-200 p-3 dark:border-gray-800">
            <p className="mb-1 text-xs font-medium text-gray-600 dark:text-gray-300">Integrity</p>
            <div className="grid gap-2 text-xs md:grid-cols-2">
              <span>Snapshot OK: {audit.integrity.snapshot_ok ? "✓" : "✗"}</span>
              <span>Expected hash: {audit.integrity.expected_model_hash.slice(0, 24)}…</span>
              <span>Snapshot hash: {audit.integrity.snapshot_hash.slice(0, 24)}…</span>
              {audit.integrity.local_source_ok != null && <span>Local source OK: {audit.integrity.local_source_ok ? "✓" : "✗"}</span>}
            </div>
          </div>

          {/* projection */}
          {audit.projection.projection_applied && (
            <div className="rounded-xl border border-amber-200 bg-amber-50 p-3 text-xs dark:border-amber-900/40 dark:bg-amber-900/10">
              <span className="font-medium">Projection active</span> — redacted fields: {audit.projection.redacted_fields.join(", ") || "none"}
            </div>
          )}

          {/* raw JSON */}
          <details className="rounded-xl border border-gray-200 dark:border-gray-800">
            <summary className="cursor-pointer px-4 py-2 text-xs font-medium text-gray-600 dark:text-gray-300">Raw Audit JSON</summary>
            <pre className="max-h-64 overflow-auto p-4 text-xs text-gray-600 dark:text-gray-400">{JSON.stringify(audit, null, 2)}</pre>
          </details>
        </div>
      )}
    </div>
  );
}

function AuditMeta({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-lg bg-gray-50 px-3 py-2 dark:bg-gray-900/30">
      <p className="text-xs text-gray-400">{label}</p>
      <p className="mt-0.5 text-sm font-medium text-gray-800 dark:text-gray-100">{value}</p>
    </div>
  );
}

/* ════════════════════════════════════════════════════════════ */
/*  Replay tab — select a decision then show replay result      */
/* ════════════════════════════════════════════════════════════ */

function ReplayTab({ tenantId, modelIds }: { tenantId: string; modelIds: string[] }) {
  const [decisions, setDecisions] = useState<DecisionListItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [selectedDecisionId, setSelectedDecisionId] = useState<string | null>(null);
  const [replay, setReplay] = useState<ReplayResponse | null>(null);
  const [replayLoading, setReplayLoading] = useState(false);
  const [replayError, setReplayError] = useState<string | null>(null);

  const loadDecisions = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const all: DecisionListItem[] = [];
      for (const modelId of modelIds) {
        const res = await getDecisions(tenantId, { modelId, limit: 100 });
        all.push(...res.items);
      }
      all.sort((a, b) => b.timestamp_ms - a.timestamp_ms);
      setDecisions(all);
      setLoaded(true);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load decisions");
    } finally {
      setLoading(false);
    }
  }, [tenantId, modelIds]);

  async function loadReplay(decisionId: string) {
    setSelectedDecisionId(decisionId);
    setReplayLoading(true);
    setReplayError(null);
    setReplay(null);
    try {
      const res = await getReplay(tenantId, decisionId);
      setReplay(res);
    } catch (err) {
      setReplayError(err instanceof Error ? err.message : "Failed to load replay");
    } finally {
      setReplayLoading(false);
    }
  }

  if (!loaded && !loading) {
    return (
      <div className="py-6 text-center">
        <button type="button" onClick={() => void loadDecisions()} className="rounded-xl bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700">
          Load Replay Data
        </button>
      </div>
    );
  }

  if (loading) return <p className="py-6 text-center text-sm text-gray-400">Loading…</p>;
  if (error) return <p className="py-4 text-sm text-red-600">{error}</p>;

  return (
    <div className="space-y-4">
      {/* decision selector */}
      <div>
        <p className="mb-2 text-xs font-medium text-gray-600 dark:text-gray-300">Select a decision to replay</p>
        <div className="max-h-48 space-y-1 overflow-y-auto">
          {decisions.map((d) => (
            <button
              key={d.decision_id}
              type="button"
              onClick={() => void loadReplay(d.decision_id)}
              className={`flex w-full items-center justify-between rounded-lg px-3 py-2 text-left text-sm transition-colors ${
                selectedDecisionId === d.decision_id
                  ? "bg-brand-50 text-brand-700 dark:bg-brand-900/20 dark:text-brand-300"
                  : "text-gray-700 hover:bg-gray-50 dark:text-gray-300 dark:hover:bg-gray-800"
              }`}
            >
              <span className="font-mono text-xs">{d.decision_id}</span>
              <span className="text-xs text-gray-400">{formatDateTime(d.timestamp_ms)}</span>
            </button>
          ))}
          {decisions.length === 0 && <p className="text-sm text-gray-400">No decisions found.</p>}
        </div>
      </div>

      {/* replay detail */}
      {replayLoading && <p className="text-sm text-gray-400">Loading replay…</p>}
      {replayError && <p className="text-sm text-red-600">{replayError}</p>}
      {replay && (
        <div className="space-y-3">
          <h3 className="text-sm font-semibold text-gray-800 dark:text-gray-100">Replay — {replay.decision_id}</h3>
          <div className="grid gap-3 md:grid-cols-3">
            <AuditMeta label="Strategy" value={replay.replay_strategy} />
            <AuditMeta label="Status" value={replay.replay_status} />
            <AuditMeta label="Alteration" value={replay.alteration_status} />
            <AuditMeta label="Original Score" value={replay.original_score.toFixed(6)} />
            <AuditMeta label="Replay Score" value={replay.replay_score.toFixed(6)} />
            <AuditMeta label="Deterministic Match" value={replay.deterministic_match ? "Yes" : "No"} />
            <AuditMeta label="Original Fingerprint" value={replay.original_fingerprint.slice(0, 20) + "…"} />
            <AuditMeta label="Replay Fingerprint" value={replay.replay_fingerprint.slice(0, 20) + "…"} />
            <AuditMeta label="Kernel Events" value={String(replay.replay_kernel_event_count)} />
            <AuditMeta label="Trace ID" value={String(replay.replay_trace_id)} />
            <AuditMeta label="Started" value={formatDateTime(replay.replay_timestamp_start)} />
            <AuditMeta label="Ended" value={formatDateTime(replay.replay_timestamp_end)} />
          </div>

          {/* integrity */}
          <div className="rounded-xl border border-gray-200 p-3 dark:border-gray-800">
            <p className="mb-1 text-xs font-medium text-gray-600 dark:text-gray-300">Integrity</p>
            <div className="grid gap-2 text-xs md:grid-cols-2">
              <span>Snapshot OK: {replay.integrity.snapshot_ok ? "✓" : "✗"}</span>
              <span>Expected hash: {replay.integrity.expected_model_hash.slice(0, 24)}…</span>
              <span>Snapshot hash: {replay.integrity.snapshot_hash.slice(0, 24)}…</span>
              {replay.integrity.local_source_ok != null && <span>Local source OK: {replay.integrity.local_source_ok ? "✓" : "✗"}</span>}
            </div>
          </div>

          {/* projection */}
          {replay.projection.projection_applied && (
            <div className="rounded-xl border border-amber-200 bg-amber-50 p-3 text-xs dark:border-amber-900/40 dark:bg-amber-900/10">
              <span className="font-medium">Projection active</span> — redacted fields: {replay.projection.redacted_fields.join(", ") || "none"}
            </div>
          )}

          {/* raw JSON */}
          <details className="rounded-xl border border-gray-200 dark:border-gray-800">
            <summary className="cursor-pointer px-4 py-2 text-xs font-medium text-gray-600 dark:text-gray-300">Raw Replay JSON</summary>
            <pre className="max-h-64 overflow-auto p-4 text-xs text-gray-600 dark:text-gray-400">{JSON.stringify(replay, null, 2)}</pre>
          </details>
        </div>
      )}
    </div>
  );
}
