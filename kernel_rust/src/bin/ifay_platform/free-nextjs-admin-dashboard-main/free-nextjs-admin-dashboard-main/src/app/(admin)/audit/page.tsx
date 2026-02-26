import type { Metadata } from "next";
import Link from "next/link";
import CopyTextButton from "@/components/platform/CopyTextButton";
import {
  defaultTenantId,
  formatDateTime,
  getAudit,
  getDecisionArtifactUrl,
  getDecisions,
  getHiddenPanels,
  type ModalityEnvelope,
} from "@/lib/ifayApi";

export const metadata: Metadata = {
  title: "Audit Export | IFAY Platform",
  description: "Generate and download audit proof JSON",
};

type PageProps = {
  searchParams: Promise<{ decision_id?: string }>;
};

export default async function AuditPage({ searchParams }: PageProps) {
  const { decision_id: selectedDecisionId } = await searchParams;

  let decisions: Awaited<ReturnType<typeof getDecisions>> | null = null;
  let listError: string | null = null;

  try {
    decisions = await getDecisions(defaultTenantId, { limit: 100 });
  } catch (error) {
    listError = error instanceof Error ? error.message : "Failed to load decisions";
  }

  let selectedAudit: Awaited<ReturnType<typeof getAudit>> | null = null;
  let auditError: string | null = null;

  if (selectedDecisionId) {
    try {
      selectedAudit = await getAudit(defaultTenantId, selectedDecisionId);
    } catch (error) {
      auditError = error instanceof Error ? error.message : "Failed to load audit payload";
    }
  }

  const dataUri = selectedAudit
    ? `data:application/json;charset=utf-8,${encodeURIComponent(JSON.stringify(selectedAudit, null, 2))}`
    : null;

  if (listError) {
    return (
      <div className="rounded-2xl border border-red-200 bg-red-50 p-5 text-red-700 dark:border-red-800/40 dark:bg-red-900/20 dark:text-red-200">
        <h1 className="text-lg font-semibold">Audit page unavailable</h1>
        <p className="mt-2 text-sm">{listError}</p>
      </div>
    );
  }

  const hiddenPanels = await getHiddenPanels(defaultTenantId).catch(() => null);
  const hiddenModelIds = new Set((hiddenPanels?.items ?? []).flatMap((panel) => panel.model_ids));
  const items = (decisions?.items ?? []).filter((item) => !hiddenModelIds.has(item.model_id));

  return (
    <div className="space-y-6">
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h1 className="text-xl font-semibold text-gray-900 dark:text-white">Audit Export</h1>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
          Export proof bundle containing model fingerprint, decision hash, replay integrity and temporal event hash.
        </p>
        <div className="mt-3 flex flex-wrap gap-2 text-xs font-medium">
          <span className="rounded-full bg-green-100 px-3 py-1 text-green-700 dark:bg-green-900/30 dark:text-green-200">
            Replay Proof Included
          </span>
          <span className="rounded-full bg-brand-100 px-3 py-1 text-brand-700 dark:bg-brand-900/30 dark:text-brand-200">
            Hash Chain Visible
          </span>
        </div>
      </div>

      {selectedAudit && (
        <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h2 className="text-base font-semibold text-gray-900 dark:text-white">Selected Decision</h2>
              <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">{selectedAudit.decision_id}</p>
              <p className="mt-1 text-xs text-gray-500 dark:text-gray-400">
                Projection: {selectedAudit.projection.view_mode}
                {selectedAudit.projection.projection_applied
                  ? ` (${selectedAudit.projection.redacted_fields.length} fields redacted)`
                  : " (full forensic view)"}
              </p>
              <div className="mt-2">
                <CopyTextButton text={selectedAudit.decision_id} label="Copy Decision ID" />
              </div>
            </div>
            {dataUri && (
              <a
                href={dataUri}
                download={`ifay-audit-${selectedAudit.decision_id}.json`}
                className="rounded-xl bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700"
              >
                Download JSON Bundle
              </a>
            )}
          </div>

          <dl className="mt-4 grid gap-3 sm:grid-cols-2">
            <Meta label="Model Hash" value={selectedAudit.model_hash} />
            <Meta label="Decision Record Hash" value={selectedAudit.decision_record_hash} />
            <Meta label="Temporal Event Hash" value={selectedAudit.temporal_event_hash} />
            <Meta label="Temporal Event Count" value={String(selectedAudit.temporal_event_count)} />
            <Meta label="Output Fingerprint" value={selectedAudit.output_fingerprint} />
            <Meta label="Trace ID" value={String(selectedAudit.trace_id)} />
            <Meta label="Runtime Adapter" value={selectedAudit.runtime_evidence.adapter_name} />
            <Meta
              label="Runtime Stage"
              value={`${selectedAudit.runtime_evidence.status} (${selectedAudit.runtime_evidence.execution_mode})`}
            />
            <Meta
              label="Runtime Route"
              value={`${selectedAudit.runtime_evidence.runtime_target} · ${selectedAudit.runtime_evidence.replay_policy}`}
            />
            <Meta
              label="Runtime Endpoint"
              value={selectedAudit.runtime_evidence.external_endpoint || "internal"}
            />
            <Meta
              label="Runtime Image Digest"
              value={selectedAudit.runtime_evidence.runtime_image_digest || "not_provided"}
            />
          </dl>

          <div className="mt-4 grid gap-4 lg:grid-cols-2">
            <AuditModalityPanel
              title="Input Rendered"
              envelope={selectedAudit.input_modality}
              tenantId={selectedAudit.tenant_id}
              decisionId={selectedAudit.decision_id}
            />
            <AuditModalityPanel
              title="Output Produced"
              envelope={selectedAudit.output_modality}
              tenantId={selectedAudit.tenant_id}
              decisionId={selectedAudit.decision_id}
            />
          </div>

          <details className="mt-4 rounded-xl border border-gray-200 dark:border-gray-800">
            <summary className="cursor-pointer px-4 py-3 text-sm font-medium text-gray-900 dark:text-white">
              View Raw Audit JSON
            </summary>
            <pre className="overflow-x-auto border-t border-gray-200 p-4 text-xs text-gray-800 dark:border-gray-800 dark:text-gray-100">
              {JSON.stringify(selectedAudit, null, 2)}
            </pre>
          </details>
        </div>
      )}

      {auditError && (
        <div className="rounded-2xl border border-red-200 bg-red-50 p-4 text-sm text-red-700 dark:border-red-800/40 dark:bg-red-900/20 dark:text-red-200">
          {auditError}
        </div>
      )}

      <div className="overflow-hidden rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-white/[0.03]">
        <div className="overflow-x-auto">
          <table className="min-w-full text-sm">
            <thead className="bg-gray-50 dark:bg-gray-900/30">
              <tr className="text-left text-gray-600 dark:text-gray-300">
                <th className="px-4 py-3 font-medium">Decision ID</th>
                <th className="px-4 py-3 font-medium">Timestamp</th>
                <th className="px-4 py-3 font-medium">Model</th>
                <th className="px-4 py-3 font-medium">Runtime</th>
                <th className="w-44 px-4 py-3 font-medium whitespace-nowrap">Action</th>
              </tr>
            </thead>
            <tbody>
              {items.map((item) => (
                <tr key={item.decision_id} className="border-t border-gray-200 dark:border-gray-800">
                  <td className="px-4 py-3 font-mono text-xs">{item.decision_id}</td>
                  <td className="px-4 py-3">{formatDateTime(item.timestamp_ms)}</td>
                  <td className="px-4 py-3 font-mono text-xs break-all">{item.model_id}</td>
                  <td className="px-4 py-3 text-xs break-words">
                    {item.execution_mode} · {item.runtime_target} · {item.runtime_status}
                  </td>
                  <td className="w-44 px-4 py-3 whitespace-nowrap">
                    <Link
                      href={`/audit?decision_id=${encodeURIComponent(item.decision_id)}`}
                      className="inline-flex items-center justify-center rounded-lg border border-gray-300 px-3 py-1.5 text-xs font-medium text-gray-700 whitespace-nowrap hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
                    >
                      Select for Export
                    </Link>
                  </td>
                </tr>
              ))}
              {items.length === 0 && (
                <tr>
                  <td colSpan={5} className="px-4 py-8 text-center text-gray-500 dark:text-gray-400">
                    No decisions available for audit export.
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

function AuditModalityPanel({
  title,
  envelope,
  tenantId,
  decisionId,
}: {
  title: string;
  envelope: ModalityEnvelope;
  tenantId: string;
  decisionId: string;
}) {
  const firstArtifact = envelope.artifact_refs[0];
  const artifactUrl = firstArtifact
    ? getDecisionArtifactUrl(tenantId, decisionId, firstArtifact.artifact_id)
    : null;

  return (
    <div className="rounded-xl border border-gray-200 bg-gray-50 p-3 dark:border-gray-800 dark:bg-gray-900/30">
      <div className="flex items-center justify-between gap-2">
        <p className="text-sm font-semibold text-gray-900 dark:text-white">{title}</p>
        <span className="rounded-full bg-gray-100 px-2 py-1 text-[11px] font-medium text-gray-700 dark:bg-gray-800 dark:text-gray-200">
          {envelope.modality}
        </span>
      </div>
      <p className="mt-2 text-xs text-gray-600 dark:text-gray-300">hash: {envelope.payload_sha256}</p>
      <p className="mt-1 text-xs text-gray-600 dark:text-gray-300">mime: {envelope.mime_type || "n/a"}</p>
      {artifactUrl && envelope.modality === "image" && (
        <div className="mt-3 space-y-2">
          <img
            src={artifactUrl}
            alt={`${title} artifact`}
            className="max-h-48 w-full rounded-lg border border-gray-200 object-contain dark:border-gray-700"
          />
          <a
            href={artifactUrl}
            target="_blank"
            rel="noreferrer"
            className="inline-block rounded-lg border border-gray-300 px-3 py-1 text-xs font-medium text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Open artifact
          </a>
        </div>
      )}
      {envelope.modality !== "image" && (
        <pre className="mt-3 max-h-40 overflow-auto rounded-lg border border-gray-200 bg-white p-2 text-[11px] text-gray-800 dark:border-gray-700 dark:bg-gray-900/20 dark:text-gray-100">
          {JSON.stringify(envelope.preview, null, 2)}
        </pre>
      )}
    </div>
  );
}

function Meta({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-xl border border-gray-200 bg-gray-50 p-3 dark:border-gray-800 dark:bg-gray-900/30">
      <p className="text-xs text-gray-500 dark:text-gray-400">{label}</p>
      <div className="mt-1 flex items-start justify-between gap-2">
        <p className="break-all text-sm font-medium text-gray-900 dark:text-white">{value}</p>
        <CopyTextButton text={value} />
      </div>
    </div>
  );
}
