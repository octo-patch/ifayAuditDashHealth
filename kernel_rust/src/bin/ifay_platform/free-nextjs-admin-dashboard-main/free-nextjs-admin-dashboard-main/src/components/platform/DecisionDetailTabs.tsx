"use client";

import { useMemo, useState } from "react";
import Link from "next/link";
import {
  getDecisionArtifactUrl,
  type DecisionDetailResponse,
  type ModalityEnvelope,
} from "@/lib/ifayApi";

type Props = {
  detail: DecisionDetailResponse;
};

type TabKey = "overview" | "io" | "technical" | "raw";

export default function DecisionDetailTabs({ detail }: Props) {
  const [activeTab, setActiveTab] = useState<TabKey>("overview");
  const [copiedValue, setCopiedValue] = useState<string | null>(null);
  const isSafeMode = detail.projection.view_mode === "safe";

  const visibleTabs = useMemo(() => {
    const tabs: Array<{ key: TabKey; label: string }> = [{ key: "overview", label: "Overview" }];
    tabs.push({ key: "io", label: "Input · Output" });
    tabs.push({ key: "technical", label: "Technical" });
    if (!isSafeMode) {
      tabs.push({ key: "raw", label: "Raw JSON" });
    }
    return tabs;
  }, [isSafeMode]);

  const resolvedActiveTab = visibleTabs.find((tab) => tab.key === activeTab)
    ? activeTab
    : visibleTabs[0]?.key ?? "overview";

  const copyToClipboard = async (value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedValue(value);
      setTimeout(() => setCopiedValue((current) => (current === value ? null : current)), 1200);
    } catch {
      // no-op for browsers without clipboard support
    }
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap gap-2">
        {visibleTabs.map((tab) => (
          <button
            key={tab.key}
            type="button"
            onClick={() => setActiveTab(tab.key)}
            className={`rounded-xl px-4 py-2 text-sm font-medium transition ${
              resolvedActiveTab === tab.key
                ? "bg-brand-600 text-white"
                : "bg-gray-100 text-gray-700 hover:bg-gray-200 dark:bg-gray-800 dark:text-gray-200 dark:hover:bg-gray-700"
            }`}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {resolvedActiveTab === "overview" && (
        <div className="space-y-4">
          <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
            <MetricCard label="Risk Score" value={detail.rendered_metrics.risk_score.toFixed(6)} />
            <MetricCard label="Threshold" value={detail.rendered_metrics.threshold.toFixed(3)} />
            <MetricCard label="Classification" value={detail.rendered_metrics.classification} />
            <MetricCard
              label="Execution Time"
              value={`${detail.rendered_metrics.execution_time_ms}ms`}
            />
          </div>

          <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
            <h2 className="text-base font-semibold text-gray-900 dark:text-white">Summary</h2>
            {detail.projection.projection_applied && (
              <p className="mt-2 text-xs text-amber-700 dark:text-amber-200">
                Safe projection applied · {detail.projection.redacted_fields.length} fields redacted.
              </p>
            )}
            <dl className="mt-4 grid gap-3 sm:grid-cols-2">
              <DataRow label="Decision ID" value={detail.summary.decision_id} />
              <DataRow label="Model" value={detail.summary.model_name || detail.summary.model_id} />
              <DataRow label="Triggered By" value={detail.summary.triggered_by} />
              <DataRow label="Actor Role" value={detail.summary.actor_role} />
              <DataRow label="Source System" value={detail.summary.source_system} />
              <DataRow label="Request ID" value={detail.summary.request_id} />
              <DataRow label="Purpose of Use" value={detail.summary.purpose_of_use} />
              <DataRow label="Model Version Status" value={detail.summary.model_version_status} />
              <DataRow label="Compliance Status" value={detail.summary.compliance_status} />
              <DataRow label="Consent Status" value={detail.summary.consent_status} />
              <DataRow label="Alteration Check" value={detail.summary.was_altered ? "altered_or_mismatch" : "not_altered"} />
              <DataRow
                label="Model Hash"
                value={detail.summary.model_hash}
                onCopy={copyToClipboard}
                copied={copiedValue === detail.summary.model_hash}
              />
              <DataRow label="Replay Status" value={detail.summary.replay_status} />
              <DataRow label="Precision" value={String(detail.summary.precision_level)} />
              <DataRow label="Confidence Margin" value={detail.rendered_metrics.confidence_margin.toFixed(6)} />
            </dl>
            <div className="mt-5 flex flex-wrap gap-2">
              <Link
                href={`/replay/${encodeURIComponent(detail.summary.decision_id)}`}
                className="rounded-xl bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700"
              >
                Replay Decision
              </Link>
              <Link
                href={`/audit?decision_id=${encodeURIComponent(detail.summary.decision_id)}`}
                className="rounded-xl border border-gray-300 px-4 py-2 text-sm font-medium text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
              >
                Export Audit JSON
              </Link>
            </div>
          </div>

          <div className="rounded-2xl border border-gray-200 bg-white p-4 dark:border-gray-800 dark:bg-white/[0.03]">
            <h3 className="text-sm font-semibold text-gray-900 dark:text-white">Forensic Metadata</h3>
            <div className="mt-3 grid gap-3 sm:grid-cols-2 lg:grid-cols-4 text-xs">
              <div className="rounded-xl border border-gray-200 bg-gray-50 p-3 dark:border-gray-800 dark:bg-gray-900/30">
                <p className="text-gray-500 dark:text-gray-400">Input Hash</p>
                <p className="mt-1 break-all font-medium text-gray-900 dark:text-white">{detail.raw_json.input_modality.payload_sha256}</p>
              </div>
              <div className="rounded-xl border border-gray-200 bg-gray-50 p-3 dark:border-gray-800 dark:bg-gray-900/30">
                <p className="text-gray-500 dark:text-gray-400">Output Hash</p>
                <p className="mt-1 break-all font-medium text-gray-900 dark:text-white">{detail.raw_json.output_modality.payload_sha256}</p>
              </div>
              <div className="rounded-xl border border-gray-200 bg-gray-50 p-3 dark:border-gray-800 dark:bg-gray-900/30">
                <p className="text-gray-500 dark:text-gray-400">Input Artifacts</p>
                <p className="mt-1 font-medium text-gray-900 dark:text-white">{detail.raw_json.input_modality.artifact_refs.length}</p>
              </div>
              <div className="rounded-xl border border-gray-200 bg-gray-50 p-3 dark:border-gray-800 dark:bg-gray-900/30">
                <p className="text-gray-500 dark:text-gray-400">Replay Status</p>
                <p className="mt-1 font-medium text-gray-900 dark:text-white">{detail.summary.replay_status}</p>
              </div>
            </div>
          </div>
        </div>
      )}

      {resolvedActiveTab === "io" && (
        <div className="rounded-2xl border border-gray-200 bg-white p-4 dark:border-gray-800 dark:bg-white/[0.03]">
          <div className="grid gap-4 lg:grid-cols-2">
            <div className="space-y-4">
              <ModalityPanel
                title="Input"
                detail={detail}
                envelope={detail.raw_json.input_modality}
                payload={detail.raw_json.input_payload}
              />
              {!isSafeMode && (
                <JsonPanel title="Input Payload" data={detail.raw_json.input_payload} onCopy={copyToClipboard} />
              )}
            </div>

            <div className="space-y-4 lg:border-l lg:border-gray-200 lg:pl-4 dark:lg:border-gray-800">
              <ModalityPanel
                title="Output"
                detail={detail}
                envelope={detail.raw_json.output_modality}
                payload={detail.raw_json.output_payload}
              />
              {!isSafeMode && (
                <JsonPanel title="Output Payload" data={detail.raw_json.output_payload} onCopy={copyToClipboard} />
              )}
            </div>
          </div>
        </div>
      )}

      {resolvedActiveTab === "technical" && (
        <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
          <h2 className="text-base font-semibold text-gray-900 dark:text-white">Technical Metadata</h2>
          <dl className="mt-4 grid gap-3 sm:grid-cols-2">
            <DataRow
              label="Model SHA256"
              value={detail.technical_metadata.model_sha256_hash}
              onCopy={copyToClipboard}
              copied={copiedValue === detail.technical_metadata.model_sha256_hash}
            />
            <DataRow
              label="Output Fingerprint"
              value={detail.technical_metadata.output_fingerprint}
              onCopy={copyToClipboard}
              copied={copiedValue === detail.technical_metadata.output_fingerprint}
            />
            <DataRow label="Trace ID" value={String(detail.technical_metadata.trace_id)} />
            <DataRow label="Container ID" value={String(detail.technical_metadata.container_id)} />
            <DataRow label="Op Code" value={String(detail.technical_metadata.op_code)} />
            <DataRow label="Param" value={String(detail.technical_metadata.param)} />
            <DataRow label="State" value={String(detail.technical_metadata.state)} />
            <DataRow label="Shift K" value={String(detail.technical_metadata.shift_k)} />
            <DataRow label="Global Op" value={String(detail.technical_metadata.global_op)} />
            <DataRow label="Global Param" value={String(detail.technical_metadata.global_param)} />
            <DataRow label="Kernel Event Count" value={String(detail.technical_metadata.kernel_event_count)} />
            <DataRow label="Snapshot Integrity" value={detail.technical_metadata.snapshot_ok ? "verified" : "failed"} />
            <DataRow
              label="Local Source Integrity"
              value={
                detail.technical_metadata.local_source_ok === undefined
                  ? "not_applicable"
                  : detail.technical_metadata.local_source_ok
                    ? "verified"
                    : "failed"
              }
            />
            <DataRow
              label="Source Drift"
              value={detail.technical_metadata.local_source_drift_detected ? "detected" : "not_detected"}
            />
            <DataRow label="Policy Version" value={detail.technical_metadata.policy_version} />
            <DataRow
              label="Compliance Failed Rules"
              value={
                detail.technical_metadata.compliance_failed_rules.length > 0
                  ? detail.technical_metadata.compliance_failed_rules.join(", ")
                  : "none"
              }
            />
            <DataRow label="Reviewer" value={detail.technical_metadata.reviewer_id || "not_set"} />
            <DataRow
              label="Override Reason"
              value={detail.technical_metadata.override_reason || "not_set"}
            />
            <DataRow
              label="Patient Pseudonym"
              value={detail.technical_metadata.patient_pseudonym || "not_provided"}
            />
            <DataRow
              label="Encounter ID"
              value={detail.technical_metadata.encounter_id || "not_provided"}
            />
            <DataRow label="Order ID" value={detail.technical_metadata.order_id || "not_provided"} />
            <DataRow
              label="Decision Record Hash"
              value={detail.technical_metadata.decision_record_hash}
              onCopy={copyToClipboard}
              copied={copiedValue === detail.technical_metadata.decision_record_hash}
            />
            <DataRow
              label="Temporal Event Hash"
              value={detail.technical_metadata.temporal_event_hash}
              onCopy={copyToClipboard}
              copied={copiedValue === detail.technical_metadata.temporal_event_hash}
            />
            <DataRow
              label="Temporal Event Count"
              value={String(detail.technical_metadata.temporal_event_count)}
            />
          </dl>
        </div>
      )}

      {resolvedActiveTab === "raw" && !isSafeMode && (
        <div className="space-y-4">
          <JsonPanel title="Input Payload" data={detail.raw_json.input_payload} onCopy={copyToClipboard} />
          <JsonPanel title="Output Payload" data={detail.raw_json.output_payload} onCopy={copyToClipboard} />
          <JsonPanel title="Replay Payload" data={detail.raw_json.replay_payload} onCopy={copyToClipboard} />
          <JsonPanel title="Audit Payload" data={detail.raw_json.audit_payload} onCopy={copyToClipboard} />
        </div>
      )}
    </div>
  );
}

function ModalityPanel({
  title,
  detail,
  envelope,
  payload,
}: {
  title: string;
  detail: DecisionDetailResponse;
  envelope: ModalityEnvelope;
  payload: unknown;
}) {
  const firstArtifact = envelope.artifact_refs[0];
  const artifactUrl = firstArtifact
    ? getDecisionArtifactUrl(
        detail.summary.tenant_id,
        detail.summary.decision_id,
        firstArtifact.artifact_id,
      )
    : null;
  const inferredImage = resolveImageSource(payload);
  const imageUrl = artifactUrl ?? inferredImage;

  return (
    <div className="rounded-2xl border border-gray-200 bg-white p-4 dark:border-gray-800 dark:bg-white/[0.03]">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-sm font-semibold text-gray-900 dark:text-white">{title}</h3>
        <span className="rounded-full bg-gray-100 px-2 py-1 text-[11px] font-medium text-gray-700 dark:bg-gray-800 dark:text-gray-200">
          {envelope.modality}
        </span>
      </div>

      <div className="mt-3 text-xs text-gray-600 dark:text-gray-300">
        <p>mime: {envelope.mime_type || "n/a"}</p>
        <p>shape: {envelope.shape?.join("x") || "n/a"}</p>
        <p>
          table: {envelope.rows ?? "n/a"} rows × {envelope.cols ?? "n/a"} cols
        </p>
      </div>

      {imageUrl && (
        <div className="mt-3 space-y-2">
          <img
            src={imageUrl}
            alt={`${title} preview`}
            className="max-h-64 w-full rounded-xl border border-gray-200 object-contain dark:border-gray-700"
          />
          {artifactUrl && (
            <a
              href={artifactUrl}
              target="_blank"
              rel="noreferrer"
              className="inline-block rounded-lg border border-gray-300 px-3 py-1.5 text-xs font-medium text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
            >
              Open original artifact
            </a>
          )}
        </div>
      )}

      {envelope.modality === "table" && (
        <TablePreview value={envelope.preview} fallback={payload} />
      )}

      {isPredictionsPayload(payload) && (
        <PredictionsPanel predictions={extractPredictions(payload)} />
      )}

      {(envelope.modality === "text" || envelope.modality === "structured" || envelope.modality === "unknown") && !isPredictionsPayload(payload) && (
        <pre className="mt-3 max-h-64 overflow-auto rounded-xl border border-gray-200 bg-gray-50 p-3 text-xs text-gray-800 dark:border-gray-700 dark:bg-gray-900/30 dark:text-gray-100">
          {JSON.stringify(envelope.preview ?? payload, null, 2)}
        </pre>
      )}

      {envelope.artifact_refs.length > 0 && (
        <div className="mt-3 rounded-xl border border-gray-200 bg-gray-50 p-3 dark:border-gray-700 dark:bg-gray-900/30">
          <p className="text-xs font-medium text-gray-700 dark:text-gray-200">Artifacts</p>
          <ul className="mt-2 space-y-1 text-[11px] text-gray-600 dark:text-gray-300">
            {envelope.artifact_refs.map((artifact) => (
              <li key={artifact.artifact_id} className="break-all">
                {artifact.artifact_id} · {artifact.mime_type || "application/octet-stream"} · {artifact.size_bytes} bytes
              </li>
            ))}
          </ul>
        </div>
      )}
    </div>
  );
}

function resolveImageSource(payload: unknown): string | null {
  if (!payload || typeof payload !== "object" || Array.isArray(payload)) {
    return null;
  }

  const candidate = payload as Record<string, unknown>;
  const imagePath = candidate.image_path;
  const imageBase64 = candidate.image_base64;

  if (typeof imageBase64 === "string" && imageBase64.trim().length > 0) {
    const raw = imageBase64.trim();
    if (raw.startsWith("data:image/")) {
      return raw;
    }
    return `data:image/png;base64,${raw}`;
  }

  if (typeof imagePath === "string" && imagePath.trim().length > 0) {
    return toFileUrl(imagePath.trim());
  }

  return null;
}

const fileApiBase =
  process.env.NEXT_PUBLIC_IFAY_API_BASE_URL || "http://127.0.0.1:8090";

function toFileUrl(pathValue: string): string {
  if (pathValue.startsWith("http://") || pathValue.startsWith("https://")) {
    return pathValue;
  }

  // Use backend file serving endpoint instead of file:// URLs (blocked by browsers)
  return `${fileApiBase}/files/serve?path=${encodeURIComponent(pathValue)}`;
}

function TablePreview({ value, fallback }: { value: unknown; fallback: unknown }) {
  const source =
    typeof value === "object" && value && "sample" in (value as Record<string, unknown>)
      ? (value as Record<string, unknown>).sample
      : fallback;
  const rows = Array.isArray(source) ? source : [];
  if (rows.length === 0) {
    return <p className="mt-3 text-xs text-gray-500 dark:text-gray-400">No table rows available.</p>;
  }

  const first = rows[0];
  const columns =
    first && typeof first === "object" && !Array.isArray(first)
      ? Object.keys(first as Record<string, unknown>)
      : [];

  return (
    <div className="mt-3 overflow-auto rounded-xl border border-gray-200 dark:border-gray-700">
      <table className="min-w-full text-xs">
        <thead className="bg-gray-50 dark:bg-gray-900/30">
          <tr>
            {columns.map((column) => (
              <th key={column} className="px-2 py-1 text-left font-medium text-gray-600 dark:text-gray-300">
                {column}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.slice(0, 20).map((row, rowIndex) => (
            <tr key={rowIndex} className="border-t border-gray-200 dark:border-gray-800">
              {columns.map((column) => (
                <td key={`${rowIndex}-${column}`} className="px-2 py-1 text-gray-700 dark:text-gray-200">
                  {String((row as Record<string, unknown>)[column] ?? "")}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function isPredictionsPayload(payload: unknown): boolean {
  if (!payload || typeof payload !== "object" || Array.isArray(payload)) {
    return false;
  }
  const candidate = payload as Record<string, unknown>;
  return "predictions" in candidate && typeof candidate.predictions === "object";
}

function extractPredictions(payload: unknown): Record<string, number> {
  if (!payload || typeof payload !== "object" || Array.isArray(payload)) {
    return {};
  }
  const candidate = payload as Record<string, unknown>;
  const predictions = candidate.predictions;
  if (predictions && typeof predictions === "object" && !Array.isArray(predictions)) {
    return predictions as Record<string, number>;
  }
  return {};
}

function PredictionsPanel({ predictions }: { predictions: Record<string, number> }) {
  const entries = Object.entries(predictions).sort(([, a], [, b]) => b - a);
  if (entries.length === 0) {
    return <p className="mt-3 text-xs text-gray-500 dark:text-gray-400">No predictions available.</p>;
  }

  return (
    <div className="mt-3 space-y-2">
      <p className="text-xs font-medium text-gray-700 dark:text-gray-200">Model Predictions</p>
      <div className="space-y-1">
        {entries.map(([label, probability]) => {
          const pct = (probability * 100).toFixed(1);
          const barWidth = Math.min(100, Math.max(0, probability * 100));
          const isHigh = probability >= 0.5;
          return (
            <div key={label} className="flex items-center gap-2">
              <div className="flex-1">
                <div className="flex items-center justify-between text-xs">
                  <span className="truncate text-gray-800 dark:text-gray-100">{label}</span>
                  <span className={`font-medium ${isHigh ? "text-red-600 dark:text-red-400" : "text-gray-600 dark:text-gray-300"}`}>
                    {pct}%
                  </span>
                </div>
                <div className="mt-0.5 h-1.5 w-full overflow-hidden rounded-full bg-gray-200 dark:bg-gray-700">
                  <div
                    className={`h-full rounded-full ${isHigh ? "bg-red-500" : "bg-blue-500"}`}
                    style={{ width: `${barWidth}%` }}
                  />
                </div>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}

function MetricCard({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-2xl border border-gray-200 bg-white p-4 dark:border-gray-800 dark:bg-white/[0.03]">
      <p className="text-xs text-gray-500 dark:text-gray-400">{label}</p>
      <p className="mt-2 text-xl font-semibold text-gray-900 dark:text-white">{value}</p>
    </div>
  );
}

function DataRow({
  label,
  value,
  onCopy,
  copied,
}: {
  label: string;
  value: string;
  onCopy?: (value: string) => Promise<void>;
  copied?: boolean;
}) {
  return (
    <div className="rounded-xl border border-gray-200 bg-gray-50 p-3 dark:border-gray-800 dark:bg-gray-900/30">
      <p className="text-xs text-gray-500 dark:text-gray-400">{label}</p>
      <div className="mt-1 flex items-start justify-between gap-2">
        <p className="break-all text-sm font-medium text-gray-900 dark:text-white">{value}</p>
        {onCopy && (
          <button
            type="button"
            onClick={() => onCopy(value)}
            className="rounded-md border border-gray-300 px-2 py-1 text-xs text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            {copied ? "Copied" : "Copy"}
          </button>
        )}
      </div>
    </div>
  );
}

function JsonPanel({
  title,
  data,
  onCopy,
}: {
  title: string;
  data: unknown;
  onCopy?: (value: string) => Promise<void>;
}) {
  const rendered = JSON.stringify(data, null, 2);
  return (
    <div className="rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-white/[0.03]">
      <div className="flex items-center justify-between border-b border-gray-200 px-4 py-3 dark:border-gray-800">
        <h3 className="text-sm font-semibold text-gray-900 dark:text-white">{title}</h3>
        {onCopy && (
          <button
            type="button"
            onClick={() => onCopy(rendered)}
            className="rounded-md border border-gray-300 px-2 py-1 text-xs text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Copy JSON
          </button>
        )}
      </div>
      <pre className="overflow-x-auto p-4 text-xs text-gray-800 dark:text-gray-100">{rendered}</pre>
    </div>
  );
}
