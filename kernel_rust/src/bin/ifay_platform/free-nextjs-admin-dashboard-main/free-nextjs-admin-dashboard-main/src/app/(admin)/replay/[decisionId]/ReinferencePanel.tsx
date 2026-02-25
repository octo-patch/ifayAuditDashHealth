"use client";

import { useState } from "react";
import type {
  ReinferenceReplayResponse,
  AuditExportReport,
  DecisionTimelineStep,
  DataQualityWarning,
  ConfidenceContext,
  ReproducibilityEnvelope,
} from "@/lib/ifayApi";

// Use same-origin Next.js API proxy routes to avoid CORS issues

type Props = {
  tenantId: string;
  decisionId: string;
};

export default function ReinferencePanel({ tenantId, decisionId }: Props) {
  const [result, setResult] = useState<ReinferenceReplayResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);

  async function runReinference() {
    setLoading(true);
    setError(null);
    try {
      const query = new URLSearchParams({ tenant_id: tenantId });
      const res = await fetch(
        `/api/replay/${encodeURIComponent(decisionId)}/reinference?${query.toString()}`,
        { method: "POST", headers: { "Content-Type": "application/json" } },
      );
      const data = await res.json().catch(() => null);
      if (!res.ok) {
        const msg =
          data && typeof data === "object" && "error" in data
            ? String(data.error)
            : `Re-inference failed: ${res.status}`;
        throw new Error(msg);
      }
      setResult(normalizeReinferenceResponse(data));
    } catch (err) {
      setError(err instanceof Error ? err.message : "Unknown error");
    } finally {
      setLoading(false);
    }
  }

  async function downloadAuditExport() {
    setExporting(true);
    try {
      const query = new URLSearchParams({
        tenant_id: tenantId,
        include_reinference: "true",
      });
      const res = await fetch(
        `/api/replay/${encodeURIComponent(decisionId)}/export?${query.toString()}`,
      );
      const report: AuditExportReport = await res.json();
      const blob = new Blob([JSON.stringify(report, null, 2)], {
        type: "application/json",
      });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `audit_report_${decisionId}.json`;
      a.click();
      URL.revokeObjectURL(url);
    } catch {
      setError("Failed to generate audit export");
    } finally {
      setExporting(false);
    }
  }

  return (
    <div className="space-y-4">
      {/* Trigger bar */}
      <div className="rounded-2xl border border-amber-200 bg-amber-50 p-5 dark:border-amber-800/40 dark:bg-amber-900/20">
        <div className="flex items-center justify-between gap-4">
          <div>
            <h2 className="text-sm font-semibold text-amber-900 dark:text-amber-100">
              Re-inference Replay
            </h2>
            <p className="mt-1 text-xs text-amber-700 dark:text-amber-300">
              Calls the registered external endpoint with the original inputs and compares live
              output against the stored decision.
            </p>
          </div>
          <div className="flex gap-2">
            <button
              onClick={runReinference}
              disabled={loading}
              className="shrink-0 rounded-lg bg-amber-600 px-4 py-2 text-sm font-medium text-white transition-colors hover:bg-amber-700 disabled:cursor-not-allowed disabled:opacity-50 dark:bg-amber-500 dark:hover:bg-amber-600"
            >
              {loading ? "Running…" : result ? "Re-run" : "Run Re-inference"}
            </button>
            <button
              onClick={downloadAuditExport}
              disabled={exporting}
              className="shrink-0 rounded-lg border border-amber-300 bg-white px-4 py-2 text-sm font-medium text-amber-700 transition-colors hover:bg-amber-50 disabled:cursor-not-allowed disabled:opacity-50 dark:border-amber-700 dark:bg-amber-900/40 dark:text-amber-200 dark:hover:bg-amber-900/60"
            >
              {exporting ? "Exporting…" : "Export Audit Report"}
            </button>
          </div>
        </div>
      </div>

      {error && (
        <div className="rounded-2xl border border-red-200 bg-red-50 p-5 text-red-700 dark:border-red-800/40 dark:bg-red-900/20 dark:text-red-200">
          <h3 className="text-sm font-semibold">Error</h3>
          <p className="mt-2 text-sm">{error}</p>
        </div>
      )}

      {result && <ReinferenceResult data={result} />}
    </div>
  );
}

function normalizeReinferenceResponse(raw: unknown): ReinferenceReplayResponse {
  const source = isRecord(raw) ? raw : {};
  const confidenceRaw = isRecord(source.confidence_context) ? source.confidence_context : {};
  const replayScore = toNumber(source.reinference_score, 0);
  const score = toNumber(confidenceRaw.score, replayScore);
  const threshold = toNumber(confidenceRaw.threshold, 0.5);
  const margin = toNumber(confidenceRaw.margin, Math.abs(score - threshold));
  const aboveThreshold = toBoolean(confidenceRaw.above_threshold, score >= threshold);
  const riskLevel =
    toStringValue(confidenceRaw.risk_level) ||
    (Math.abs(margin) <= 0.05 ? "borderline" : aboveThreshold ? "low_risk" : "high_risk");

  const normalizedFieldDrifts = toArray(source.field_drifts).map((item) => {
    const drift = isRecord(item) ? item : {};
    const originalValue = drift.original_value;
    const reinferenceValue = drift.reinference_value;
    const originalNumber = typeof originalValue === "number" ? originalValue : undefined;
    const reinferenceNumber = typeof reinferenceValue === "number" ? reinferenceValue : undefined;
    const amount = toOptionalNumber(drift.drift_amount) ?? toOptionalNumber(drift.drift_magnitude);
    const driftDirection =
      toStringValue(drift.drift_direction) ||
      (originalNumber == null || reinferenceNumber == null
        ? "changed"
        : reinferenceNumber === originalNumber
          ? "unchanged"
          : reinferenceNumber > originalNumber
            ? "increased"
            : "decreased");

    return {
      field_name: toStringValue(drift.field_name) || toStringValue(drift.field) || "unknown_field",
      original_value: originalValue ?? null,
      reinference_value: reinferenceValue ?? null,
      drift_amount: amount,
      drift_direction: driftDirection,
    };
  });

  const normalizedTimeline = toArray(source.decision_timeline).map((item, idx) => {
    const step = isRecord(item) ? item : {};
    return {
      step_number: toNumber(step.step_number, idx + 1),
      stage: toStringValue(step.stage) || toStringValue(step.step) || `step_${idx + 1}`,
      status: toStringValue(step.status) || "completed",
      description: toStringValue(step.description) || toStringValue(step.detail) || "",
      timestamp_ms: toNumber(step.timestamp_ms, 0),
      duration_ms: toNumber(step.duration_ms, 0),
    };
  });

  const normalizedWarnings = toArray(source.data_quality_warnings).map((item) => {
    const warning = isRecord(item) ? item : {};
    return {
      severity: toStringValue(warning.severity) || "low",
      category: toStringValue(warning.category) || toStringValue(warning.code) || "runtime",
      message: toStringValue(warning.message) || "No message provided",
      field: toStringValue(warning.field),
    };
  });

  const envelopeRaw = isRecord(source.reproducibility_envelope)
    ? source.reproducibility_envelope
    : {};
  const normalizedEnvelope = {
    model_version_hash:
      toStringValue(envelopeRaw.model_version_hash) ||
      toStringValue(envelopeRaw.environment_hash) ||
      toStringValue(source.model_hash) ||
      "unknown",
    model_name: toStringValue(envelopeRaw.model_name) || toStringValue(source.model_name) || null,
    model_registered_at_ms: toNumber(envelopeRaw.model_registered_at_ms, 0),
    runtime_target: toStringValue(envelopeRaw.runtime_target) || toStringValue(source.runtime_target) || "internal_ifay",
    execution_mode: toStringValue(envelopeRaw.execution_mode) || toStringValue(source.execution_mode) || "internal",
    adapter_hint: toStringValue(envelopeRaw.adapter_hint) || "deterministic_runtime",
    external_endpoint:
      toStringValue(envelopeRaw.external_endpoint) ||
      toStringValue(source.reinference_endpoint_called) ||
      undefined,
    timeout_ms: toNumber(envelopeRaw.timeout_ms, 0),
    max_retries: toNumber(envelopeRaw.max_retries, 0),
    numeric_precision_digits: toNumber(envelopeRaw.numeric_precision_digits, 6),
    replay_policy: toStringValue(envelopeRaw.replay_policy) || "replayable",
    rollout_stage: toStringValue(envelopeRaw.rollout_stage) || "full_cutover",
    canary_percentage: toNumber(envelopeRaw.canary_percentage, 100),
    decision_threshold: toNumber(envelopeRaw.decision_threshold, threshold),
    platform_version: toStringValue(envelopeRaw.platform_version) || "ifay_platform",
    replay_performed_at_ms:
      toNumber(envelopeRaw.replay_performed_at_ms, toNumber(source.reinference_timestamp_ms, 0)),
    deterministic_guarantee: toBoolean(
      envelopeRaw.deterministic_guarantee,
      toBoolean(envelopeRaw.deterministic, true),
    ),
  };

  return {
    tenant_id: toStringValue(source.tenant_id) || "",
    decision_id: toStringValue(source.decision_id) || "",
    model_id: toStringValue(source.model_id) || "",
    model_name: toStringValue(source.model_name) || null,
    execution_mode: normalizedEnvelope.execution_mode as ReinferenceReplayResponse["execution_mode"],
    runtime_target: normalizedEnvelope.runtime_target as ReinferenceReplayResponse["runtime_target"],
    reinference_endpoint_called: toStringValue(source.reinference_endpoint_called) || "",
    reinference_http_status: toNumber(source.reinference_http_status, 200),
    reinference_latency_ms: toNumber(source.reinference_latency_ms, 0),
    model_hash_at_decision_time: toStringValue(source.model_hash_at_decision_time) || "",
    model_hash: toStringValue(source.model_hash) || "",
    model_hash_match: toBoolean(source.model_hash_match, false),
    original_score: toNumber(source.original_score, 0),
    reinference_score: replayScore,
    score_drift: toNumber(source.score_drift, 0),
    drift_status: toStringValue(source.drift_status) || "unknown",
    outputs_match: toBoolean(source.outputs_match, false),
    original_fingerprint: toStringValue(source.original_fingerprint) || "",
    reinference_fingerprint: toStringValue(source.reinference_fingerprint) || "",
    original_event_time_ms: toNumber(source.original_event_time_ms, 0),
    reinference_timestamp_ms: toNumber(source.reinference_timestamp_ms, 0),
    original_input: source.original_input ?? null,
    reinference_request_payload: source.reinference_request_payload ?? null,
    original_output: source.original_output ?? null,
    reinference_output: source.reinference_output ?? null,
    field_drifts: normalizedFieldDrifts,
    explanation: toStringValue(source.explanation) || "",
    decision_timeline: normalizedTimeline,
    data_quality_warnings: normalizedWarnings,
    confidence_context: {
      score,
      threshold,
      margin,
      above_threshold: aboveThreshold,
      risk_level: riskLevel,
    },
    reproducibility_envelope:
      normalizedEnvelope as ReinferenceReplayResponse["reproducibility_envelope"],
    provenance: isRecord(source.provenance)
      ? {
          actor_id: toStringValue(source.provenance.actor_id) || "",
          actor_role: toStringValue(source.provenance.actor_role) || "",
          source_system: toStringValue(source.provenance.source_system) || "",
          request_id: toStringValue(source.provenance.request_id) || "",
          purpose_of_use: toStringValue(source.provenance.purpose_of_use) || "",
          triggered_at_ms: toNumber(source.provenance.triggered_at_ms, 0),
        }
      : {
          actor_id: "",
          actor_role: "",
          source_system: "",
          request_id: "",
          purpose_of_use: "",
          triggered_at_ms: 0,
        },
    clinical_context: isRecord(source.clinical_context)
      ? {
          patient_pseudonym: toStringValue(source.clinical_context.patient_pseudonym) || undefined,
          encounter_id: toStringValue(source.clinical_context.encounter_id) || undefined,
          order_id: toStringValue(source.clinical_context.order_id) || undefined,
        }
      : {},
    compliance: isRecord(source.compliance)
      ? {
          policy_version: toStringValue(source.compliance.policy_version) || "",
          consent_status: toStringValue(source.compliance.consent_status) || "",
          compliant: toBoolean(source.compliance.compliant, false),
          failed_rules: toArray(source.compliance.failed_rules)
            .map((rule) => toStringValue(rule))
            .filter((rule): rule is string => Boolean(rule)),
          reviewer_id: toStringValue(source.compliance.reviewer_id) || undefined,
          override_reason: toStringValue(source.compliance.override_reason) || undefined,
          evaluated_at_ms: toNumber(source.compliance.evaluated_at_ms, 0),
        }
      : {
          policy_version: "",
          consent_status: "",
          compliant: false,
          failed_rules: [],
          reviewer_id: undefined,
          override_reason: undefined,
          evaluated_at_ms: 0,
        },
  };
}

function toArray(value: unknown): unknown[] {
  return Array.isArray(value) ? value : [];
}

function toStringValue(value: unknown): string | undefined {
  return typeof value === "string" ? value : undefined;
}

function toNumber(value: unknown, fallback: number): number {
  return typeof value === "number" && Number.isFinite(value) ? value : fallback;
}

function toOptionalNumber(value: unknown): number | undefined {
  return typeof value === "number" && Number.isFinite(value) ? value : undefined;
}

function toBoolean(value: unknown, fallback: boolean): boolean {
  return typeof value === "boolean" ? value : fallback;
}

/* ─── Result display ─── */

function ReinferenceResult({ data }: { data: ReinferenceReplayResponse }) {
  const driftPct = (data.score_drift * 100).toFixed(2);
  const driftColor =
    Math.abs(data.score_drift) < 0.01
      ? "text-green-600 dark:text-green-400"
      : Math.abs(data.score_drift) < 0.05
        ? "text-amber-600 dark:text-amber-400"
        : "text-red-600 dark:text-red-400";

  return (
    <div className="space-y-4">
      {/* ── Data Quality Warnings ── */}
      {data.data_quality_warnings.length > 0 && (
        <WarningsPanel warnings={data.data_quality_warnings} />
      )}

      {/* ── Explanation ── */}
      <div className="rounded-2xl border border-purple-200 bg-purple-50 p-5 dark:border-purple-800/40 dark:bg-purple-900/20">
        <h3 className="text-sm font-semibold text-purple-900 dark:text-purple-100">
          Re-inference Summary
        </h3>
        <p className="mt-2 text-sm leading-relaxed text-purple-800 dark:text-purple-200">
          {data.explanation}
        </p>
      </div>

      {/* ── Confidence & Risk ── */}
      <ConfidencePanel ctx={data.confidence_context} />

      {/* ── Model & Endpoint ── */}
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h3 className="text-sm font-semibold text-gray-900 dark:text-white">
          Model &amp; Endpoint
        </h3>
        <div className="mt-3 grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          <Field label="Model Name" value={data.model_name || "Unnamed"} />
          <Field label="Execution Mode" value={data.execution_mode} />
          <Field label="Runtime Target" value={data.runtime_target} />
          <Field label="Endpoint Called" value={data.reinference_endpoint_called} />
          <Field label="HTTP Status" value={String(data.reinference_http_status)} />
          <Field label="Latency" value={`${data.reinference_latency_ms} ms`} />
        </div>
        <div className="mt-3 grid gap-3 sm:grid-cols-2">
          <Field label="Hash at Decision Time" value={data.model_hash_at_decision_time} mono />
          <Field label="Current Hash" value={data.model_hash} mono />
        </div>
        <div className="mt-2 flex items-center gap-2">
          <span
            className={`inline-block h-2.5 w-2.5 rounded-full ${data.model_hash_match ? "bg-green-500" : "bg-red-500"}`}
          />
          <span className="text-xs text-gray-600 dark:text-gray-300">
            {data.model_hash_match
              ? "Model hash matches — same model version"
              : "Model hash CHANGED — model may have been updated"}
          </span>
        </div>
      </div>

      {/* ── Score Comparison ── */}
      <div className="grid gap-4 lg:grid-cols-3">
        <ScoreCard
          title="Original Score"
          score={data.original_score}
          fingerprint={data.original_fingerprint}
          time={data.original_event_time_ms}
        />
        <ScoreCard
          title="Re-inference Score"
          score={data.reinference_score}
          fingerprint={data.reinference_fingerprint}
          time={data.reinference_timestamp_ms}
        />
        <div className="flex flex-col items-center justify-center rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
          <p className="text-xs text-gray-500 dark:text-gray-400">Score Drift</p>
          <p className={`mt-1 text-3xl font-bold ${driftColor}`}>{driftPct}%</p>
          <span
            className={`mt-2 rounded-full px-3 py-0.5 text-xs font-medium ${
              data.outputs_match
                ? "bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-300"
                : "bg-red-100 text-red-700 dark:bg-red-900/30 dark:text-red-300"
            }`}
          >
            {data.outputs_match ? "Outputs Match" : "Outputs Differ"}
          </span>
          <p className="mt-1 text-xs text-gray-500 dark:text-gray-400">
            Drift status: {data.drift_status}
          </p>
        </div>
      </div>

      {/* ── Side-by-side Payloads ── */}
      <div className="grid gap-4 lg:grid-cols-2">
        <PayloadBlock title="Original Input" data={data.original_input} />
        <PayloadBlock title="Request Payload Sent" data={data.reinference_request_payload} />
        <PayloadBlock title="Original Output" data={data.original_output} />
        <PayloadBlock title="Re-inference Output" data={data.reinference_output} />
      </div>

      {/* ── Field Drifts ── */}
      {data.field_drifts.length > 0 && (
        <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
          <h3 className="text-sm font-semibold text-gray-900 dark:text-white">
            Field-level Drift
          </h3>
          <div className="mt-3 overflow-x-auto">
            <table className="min-w-full text-left text-xs">
              <thead>
                <tr className="border-b border-gray-200 dark:border-gray-700">
                  <th className="pb-2 pr-4 font-medium text-gray-500 dark:text-gray-400">Field</th>
                  <th className="pb-2 pr-4 font-medium text-gray-500 dark:text-gray-400">Original</th>
                  <th className="pb-2 pr-4 font-medium text-gray-500 dark:text-gray-400">Re-inference</th>
                  <th className="pb-2 pr-4 font-medium text-gray-500 dark:text-gray-400">Drift</th>
                  <th className="pb-2 font-medium text-gray-500 dark:text-gray-400">Direction</th>
                </tr>
              </thead>
              <tbody>
                {data.field_drifts.map((fd) => (
                  <tr
                    key={fd.field_name}
                    className="border-b border-gray-100 dark:border-gray-800"
                  >
                    <td className="py-1.5 pr-4 font-medium text-gray-800 dark:text-gray-100">
                      {fd.field_name}
                    </td>
                    <td className="py-1.5 pr-4 font-mono text-gray-600 dark:text-gray-300">
                      {formatVal(fd.original_value)}
                    </td>
                    <td className="py-1.5 pr-4 font-mono text-gray-600 dark:text-gray-300">
                      {formatVal(fd.reinference_value)}
                    </td>
                    <td className="py-1.5 pr-4 font-mono text-gray-600 dark:text-gray-300">
                      {fd.drift_amount != null ? fd.drift_amount.toFixed(6) : "—"}
                    </td>
                    <td className="py-1.5">
                      <DriftBadge direction={fd.drift_direction} />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* ── Decision Timeline ── */}
      {data.decision_timeline.length > 0 && (
        <TimelinePanel steps={data.decision_timeline} />
      )}

      {/* ── Reproducibility Envelope ── */}
      <EnvelopePanel envelope={data.reproducibility_envelope} />

      {/* ── Provenance & Clinical Context ── */}
      <div className="grid gap-4 lg:grid-cols-2">
        <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
          <h3 className="text-sm font-semibold text-gray-900 dark:text-white">Provenance</h3>
          <div className="mt-3 grid gap-2 sm:grid-cols-2">
            <Field label="Actor" value={data.provenance.actor_id} />
            <Field label="Role" value={data.provenance.actor_role} />
            <Field label="Source System" value={data.provenance.source_system} />
            <Field label="Purpose" value={data.provenance.purpose_of_use} />
            <Field label="Request ID" value={data.provenance.request_id} mono />
            <Field label="Triggered At" value={fmtTs(data.provenance.triggered_at_ms)} />
          </div>
        </div>
        <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
          <h3 className="text-sm font-semibold text-gray-900 dark:text-white">
            Clinical Context
          </h3>
          <div className="mt-3 grid gap-2 sm:grid-cols-2">
            <Field label="Patient Pseudonym" value={data.clinical_context.patient_pseudonym || "N/A"} />
            <Field label="Encounter ID" value={data.clinical_context.encounter_id || "N/A"} />
            <Field label="Order ID" value={data.clinical_context.order_id || "N/A"} />
          </div>
        </div>
      </div>

      {/* ── Compliance ── */}
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h3 className="text-sm font-semibold text-gray-900 dark:text-white">Compliance</h3>
        <div className="mt-3 grid gap-3 sm:grid-cols-3">
          <Field label="Policy Version" value={data.compliance.policy_version} />
          <Field label="Consent Status" value={data.compliance.consent_status} />
          <div>
            <p className="text-xs text-gray-500 dark:text-gray-400">Compliant</p>
            <span
              className={`mt-0.5 inline-block rounded-full px-2 py-0.5 text-xs font-medium ${
                data.compliance.compliant
                  ? "bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-300"
                  : "bg-red-100 text-red-700 dark:bg-red-900/30 dark:text-red-300"
              }`}
            >
              {data.compliance.compliant ? "Yes" : "No"}
            </span>
          </div>
        </div>
        {data.compliance.failed_rules.length > 0 && (
          <div className="mt-3">
            <p className="text-xs text-gray-500 dark:text-gray-400">Failed Rules</p>
            <ul className="mt-1 list-disc pl-4 text-xs text-red-600 dark:text-red-400">
              {data.compliance.failed_rules.map((rule) => (
                <li key={rule}>{rule}</li>
              ))}
            </ul>
          </div>
        )}
      </div>
    </div>
  );
}

/* ─── New audit layer panels ─── */

function WarningsPanel({ warnings }: { warnings: DataQualityWarning[] }) {
  const severityColor: Record<string, string> = {
    high: "border-red-300 bg-red-50 dark:border-red-800/40 dark:bg-red-900/20",
    medium: "border-amber-300 bg-amber-50 dark:border-amber-800/40 dark:bg-amber-900/20",
    low: "border-blue-300 bg-blue-50 dark:border-blue-800/40 dark:bg-blue-900/20",
  };
  const textColor: Record<string, string> = {
    high: "text-red-800 dark:text-red-200",
    medium: "text-amber-800 dark:text-amber-200",
    low: "text-blue-800 dark:text-blue-200",
  };
  return (
    <div className="space-y-2">
      {warnings.map((w, i) => (
        <div
          key={i}
          className={`rounded-xl border p-3 ${severityColor[w.severity] || severityColor.low}`}
        >
          <div className="flex items-center gap-2">
            <span
              className={`rounded-full px-2 py-0.5 text-[10px] font-bold uppercase ${
                w.severity === "high"
                  ? "bg-red-200 text-red-800 dark:bg-red-800 dark:text-red-100"
                  : w.severity === "medium"
                    ? "bg-amber-200 text-amber-800 dark:bg-amber-800 dark:text-amber-100"
                    : "bg-blue-200 text-blue-800 dark:bg-blue-800 dark:text-blue-100"
              }`}
            >
              {w.severity}
            </span>
            <span className={`text-xs font-medium ${textColor[w.severity] || textColor.low}`}>
              {w.category}
            </span>
            {w.field && (
              <span className="rounded bg-gray-200 px-1.5 py-0.5 font-mono text-[10px] text-gray-700 dark:bg-gray-700 dark:text-gray-200">
                {w.field}
              </span>
            )}
          </div>
          <p className={`mt-1 text-xs ${textColor[w.severity] || textColor.low}`}>{w.message}</p>
        </div>
      ))}
    </div>
  );
}

function ConfidencePanel({ ctx }: { ctx: ConfidenceContext }) {
  const riskColor =
    ctx.risk_level === "borderline"
      ? "text-amber-600 dark:text-amber-400"
      : ctx.above_threshold
        ? "text-green-600 dark:text-green-400"
        : "text-red-600 dark:text-red-400";

  const riskBg =
    ctx.risk_level === "borderline"
      ? "border-amber-200 bg-amber-50 dark:border-amber-800/40 dark:bg-amber-900/20"
      : ctx.above_threshold
        ? "border-green-200 bg-green-50 dark:border-green-800/40 dark:bg-green-900/20"
        : "border-red-200 bg-red-50 dark:border-red-800/40 dark:bg-red-900/20";

  return (
    <div className={`rounded-2xl border p-5 ${riskBg}`}>
      <h3 className={`text-sm font-semibold ${riskColor}`}>
        Confidence &amp; Risk Assessment
      </h3>
      <div className="mt-3 grid gap-4 sm:grid-cols-4">
        <div>
          <p className="text-xs text-gray-500 dark:text-gray-400">Score</p>
          <p className="mt-0.5 text-lg font-bold text-gray-900 dark:text-white">
            {ctx.score.toFixed(4)}
          </p>
        </div>
        <div>
          <p className="text-xs text-gray-500 dark:text-gray-400">Threshold</p>
          <p className="mt-0.5 text-lg font-bold text-gray-900 dark:text-white">
            {ctx.threshold.toFixed(4)}
          </p>
        </div>
        <div>
          <p className="text-xs text-gray-500 dark:text-gray-400">Margin</p>
          <p className="mt-0.5 text-lg font-bold text-gray-900 dark:text-white">
            {ctx.margin.toFixed(4)}
          </p>
        </div>
        <div>
          <p className="text-xs text-gray-500 dark:text-gray-400">Risk Level</p>
          <p className={`mt-0.5 text-lg font-bold ${riskColor}`}>
            {ctx.risk_level.replace(/_/g, " ")}
          </p>
        </div>
      </div>
      {/* Threshold bar */}
      <div className="mt-4">
        <div className="relative h-3 w-full overflow-hidden rounded-full bg-gray-200 dark:bg-gray-700">
          <div
            className={`absolute left-0 top-0 h-full rounded-full ${ctx.above_threshold ? "bg-green-500" : "bg-red-500"}`}
            style={{ width: `${Math.min(100, Math.max(0, ctx.score * 100))}%` }}
          />
          <div
            className="absolute top-0 h-full w-0.5 bg-gray-900 dark:bg-white"
            style={{ left: `${Math.min(100, Math.max(0, ctx.threshold * 100))}%` }}
          />
        </div>
        <div className="mt-1 flex justify-between text-[10px] text-gray-500 dark:text-gray-400">
          <span>0.0</span>
          <span>Threshold: {ctx.threshold.toFixed(2)}</span>
          <span>1.0</span>
        </div>
      </div>
    </div>
  );
}

function TimelinePanel({ steps }: { steps: DecisionTimelineStep[] }) {
  return (
    <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
      <h3 className="text-sm font-semibold text-gray-900 dark:text-white">Decision Timeline</h3>
      <div className="mt-4 space-y-0">
        {steps.map((step, idx) => {
          const statusColor =
            step.status === "success" || step.status === "recorded" || step.status === "passed" || step.status === "completed"
              ? "bg-green-500"
              : step.status === "failed"
                ? "bg-red-500"
                : "bg-gray-400";
          return (
            <div key={step.step_number} className="flex gap-3">
              {/* vertical line + dot */}
              <div className="flex flex-col items-center">
                <div className={`h-3 w-3 rounded-full ${statusColor} shrink-0`} />
                {idx < steps.length - 1 && (
                  <div className="w-px flex-1 bg-gray-300 dark:bg-gray-600" />
                )}
              </div>
              <div className="pb-4">
                <p className="text-xs font-medium text-gray-900 dark:text-white">
                  {step.stage.replace(/_/g, " ")}
                </p>
                <p className="text-xs text-gray-600 dark:text-gray-300">{step.description}</p>
                <div className="mt-1 flex gap-3 text-[10px] text-gray-500 dark:text-gray-400">
                  <span>{fmtTs(step.timestamp_ms)}</span>
                  {step.duration_ms > 0 && <span>{step.duration_ms}ms</span>}
                </div>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}

function EnvelopePanel({ envelope }: { envelope: ReproducibilityEnvelope }) {
  return (
    <div className="rounded-2xl border border-indigo-200 bg-indigo-50 p-5 dark:border-indigo-800/40 dark:bg-indigo-900/20">
      <h3 className="text-sm font-semibold text-indigo-900 dark:text-indigo-100">
        Reproducibility Envelope
      </h3>
      <div className="mt-3 grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
        <Field label="Model Version Hash" value={envelope.model_version_hash} mono />
        <Field label="Model Name" value={envelope.model_name || "Unnamed"} />
        <Field label="Registered At" value={fmtTs(envelope.model_registered_at_ms)} />
        <Field label="Runtime Target" value={envelope.runtime_target} />
        <Field label="Execution Mode" value={envelope.execution_mode} />
        <Field label="Adapter Hint" value={envelope.adapter_hint} />
        <Field label="Endpoint" value={envelope.external_endpoint || "N/A"} />
        <Field label="Timeout" value={`${envelope.timeout_ms}ms`} />
        <Field label="Max Retries" value={String(envelope.max_retries)} />
        <Field label="Numeric Precision" value={`${envelope.numeric_precision_digits} digits`} />
        <Field label="Replay Policy" value={envelope.replay_policy} />
        <Field label="Rollout Stage" value={envelope.rollout_stage} />
        <Field label="Canary %" value={`${envelope.canary_percentage}%`} />
        <Field label="Decision Threshold" value={envelope.decision_threshold.toFixed(2)} />
        <Field label="Platform Version" value={envelope.platform_version} />
        <Field label="Replayed At" value={fmtTs(envelope.replay_performed_at_ms)} />
      </div>
      <div className="mt-3 flex items-center gap-2">
        <span
          className={`inline-block h-2.5 w-2.5 rounded-full ${envelope.deterministic_guarantee ? "bg-green-500" : "bg-amber-500"}`}
        />
        <span className="text-xs text-indigo-700 dark:text-indigo-300">
          {envelope.deterministic_guarantee
            ? "Deterministic guarantee: model runs in internal deterministic mode"
            : "Non-deterministic: external model may produce varying outputs"}
        </span>
      </div>
    </div>
  );
}

/* ─── Helpers ─── */

function fmtTs(ms: number): string {
  if (!ms) return "N/A";
  return new Date(ms).toLocaleString();
}

function Field({
  label,
  value,
  mono,
}: {
  label: string;
  value: string;
  mono?: boolean;
}) {
  return (
    <div>
      <p className="text-xs text-gray-500 dark:text-gray-400">{label}</p>
      <p
        className={`mt-0.5 break-all text-sm text-gray-900 dark:text-white ${mono ? "font-mono text-xs" : ""}`}
      >
        {value}
      </p>
    </div>
  );
}

function ScoreCard({
  title,
  score,
  fingerprint,
  time,
}: {
  title: string;
  score: number;
  fingerprint: string;
  time: number;
}) {
  const ts = new Date(time).toLocaleString();
  return (
    <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
      <p className="text-xs font-medium text-gray-500 dark:text-gray-400">{title}</p>
      <p className="mt-1 text-2xl font-semibold text-gray-900 dark:text-white">
        {score.toFixed(6)}
      </p>
      <p className="mt-2 text-xs text-gray-500 dark:text-gray-400">Fingerprint</p>
      <p className="mt-0.5 break-all font-mono text-xs text-gray-600 dark:text-gray-300">
        {fingerprint}
      </p>
      <p className="mt-2 text-xs text-gray-400 dark:text-gray-500">{ts}</p>
    </div>
  );
}

function PayloadBlock({ title, data }: { title: string; data: unknown }) {
  const normalized = normalizePayload(data);

  if (
    !normalized ||
    (typeof normalized === "object" &&
      !Array.isArray(normalized) &&
      Object.keys(normalized as Record<string, unknown>).length === 0)
  ) {
    return (
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h4 className="text-sm font-semibold text-gray-900 dark:text-white">{title}</h4>
        <p className="mt-2 text-xs text-gray-500 dark:text-gray-400">No data</p>
      </div>
    );
  }

  const obj = isRecord(normalized) ? normalized : null;
  const predictions =
    obj && isRecord(obj.predictions)
      ? (Object.fromEntries(
          Object.entries(obj.predictions).filter(([, value]) => typeof value === "number"),
        ) as Record<string, number>)
      : null;
  const imageUrl = resolveImageSource(normalized);
  const audioUrl = resolveAudioSource(normalized);
  const documentUrl = resolveDocumentSource(normalized);
  const timeSeriesPoints = extractTimeSeriesPoints(normalized);
  const tableRows = extractTableRows(normalized);
  const hasSpecialPreview = Boolean(
    imageUrl || audioUrl || documentUrl || timeSeriesPoints.length > 0 || tableRows.length > 0,
  );

  return (
    <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
      <h4 className="text-sm font-semibold text-gray-900 dark:text-white">{title}</h4>
      {imageUrl && <ImagePreview source={imageUrl} />}
      {audioUrl && <AudioPreview source={audioUrl} />}
      {documentUrl && <DocumentPreview source={documentUrl} />}
      {timeSeriesPoints.length > 0 && <TimeSeriesPreview points={timeSeriesPoints} />}
      {tableRows.length > 0 && <TablePreview rows={tableRows} />}
      {predictions ? (
        <div className="mt-3 space-y-1.5">
          {Object.entries(predictions)
            .sort(([, a], [, b]) => b - a)
            .map(([label, prob]) => {
              const pct = (prob * 100).toFixed(1);
              const w = Math.min(100, Math.max(0, prob * 100));
              const high = prob >= 0.5;
              return (
                <div key={label} className="flex items-center gap-2">
                  <span className="w-32 shrink-0 truncate text-xs text-gray-700 dark:text-gray-200">
                    {label}
                  </span>
                  <div className="flex-1">
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-gray-200 dark:bg-gray-700">
                      <div
                        className={`h-full rounded-full ${high ? "bg-red-500" : "bg-blue-500"}`}
                        style={{ width: `${w}%` }}
                      />
                    </div>
                  </div>
                  <span
                    className={`w-12 text-right text-xs font-medium ${high ? "text-red-600 dark:text-red-400" : "text-gray-600 dark:text-gray-300"}`}
                  >
                    {pct}%
                  </span>
                </div>
              );
            })}
          {obj &&
            Object.entries(obj)
              .filter(([k]) => k !== "predictions")
              .map(([k, v]) => (
                <div key={k} className="mt-2 rounded-lg border border-gray-100 p-2 dark:border-gray-800">
                  <p className="text-xs font-medium text-gray-500 dark:text-gray-400">{k}</p>
                  <div className="mt-1">
                    <StructuredValue value={normalizePayload(v)} depth={0} />
                  </div>
                </div>
              ))}
        </div>
      ) : (
        !hasSpecialPreview && (
          <div className="mt-3 rounded-xl border border-gray-200 bg-gray-50 p-3 dark:border-gray-700 dark:bg-gray-900/30">
            <StructuredValue value={normalized} depth={0} />
          </div>
        )
      )}
    </div>
  );
}

type TimeSeriesPoint = {
  index: number;
  value: number;
  label?: string;
};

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

function resolveAudioSource(payload: unknown): string | null {
  if (!payload || typeof payload !== "object" || Array.isArray(payload)) {
    return null;
  }
  const candidate = payload as Record<string, unknown>;
  const audioBase64 =
    (typeof candidate.audio_base64 === "string" && candidate.audio_base64) ||
    (typeof candidate.wav_base64 === "string" && candidate.wav_base64) ||
    (typeof candidate.speech_base64 === "string" && candidate.speech_base64) ||
    (typeof candidate.sound_base64 === "string" && candidate.sound_base64);
  const audioPath =
    (typeof candidate.audio_path === "string" && candidate.audio_path) ||
    (typeof candidate.wav_path === "string" && candidate.wav_path) ||
    (typeof candidate.mp3_path === "string" && candidate.mp3_path) ||
    (typeof candidate.sound_path === "string" && candidate.sound_path);

  if (audioBase64 && audioBase64.trim().length > 0) {
    const raw = audioBase64.trim();
    if (raw.startsWith("data:audio/")) {
      return raw;
    }
    return `data:audio/wav;base64,${raw}`;
  }

  if (audioPath && audioPath.trim().length > 0) {
    return toFileUrl(audioPath.trim());
  }

  return null;
}

function resolveDocumentSource(payload: unknown): string | null {
  if (!payload || typeof payload !== "object" || Array.isArray(payload)) {
    return null;
  }
  const candidate = payload as Record<string, unknown>;
  const documentBase64 =
    (typeof candidate.document_base64 === "string" && candidate.document_base64) ||
    (typeof candidate.pdf_base64 === "string" && candidate.pdf_base64) ||
    (typeof candidate.file_base64 === "string" && candidate.file_base64);
  const documentPath =
    (typeof candidate.document_path === "string" && candidate.document_path) ||
    (typeof candidate.file_path === "string" && candidate.file_path) ||
    (typeof candidate.document_url === "string" && candidate.document_url);

  if (documentBase64 && documentBase64.trim().length > 0) {
    const raw = documentBase64.trim();
    if (raw.startsWith("data:application/pdf")) {
      return raw;
    }
    return `data:application/pdf;base64,${raw}`;
  }

  if (documentPath && documentPath.trim().length > 0) {
    return toFileUrl(documentPath.trim());
  }

  return null;
}

function extractTimeSeriesPoints(payload: unknown): TimeSeriesPoint[] {
  if (!payload || typeof payload !== "object" || Array.isArray(payload)) {
    return [];
  }
  const candidate = payload as Record<string, unknown>;
  const source =
    (Array.isArray(candidate.time_series) && candidate.time_series) ||
    (Array.isArray(candidate.series) && candidate.series) ||
    (Array.isArray(candidate.signal) && candidate.signal) ||
    null;
  if (!source) {
    return [];
  }

  const points: TimeSeriesPoint[] = [];
  for (let index = 0; index < source.length; index += 1) {
    const value = source[index];
    if (typeof value === "number" && Number.isFinite(value)) {
      points.push({ index, value });
      continue;
    }
    if (value && typeof value === "object" && !Array.isArray(value)) {
      const item = value as Record<string, unknown>;
      const numericValue =
        (typeof item.value === "number" && item.value) ||
        (typeof item.y === "number" && item.y) ||
        (typeof item.score === "number" && item.score);
      if (typeof numericValue === "number" && Number.isFinite(numericValue)) {
        const label =
          (typeof item.timestamp === "string" && item.timestamp) ||
          (typeof item.ts === "string" && item.ts) ||
          (typeof item.time === "string" && item.time) ||
          undefined;
        points.push({ index, value: numericValue, label });
      }
    }
  }

  return points;
}

function extractTableRows(payload: unknown): Array<Record<string, unknown>> {
  if (Array.isArray(payload)) {
    return payload.filter(isRecord) as Array<Record<string, unknown>>;
  }
  if (!isRecord(payload)) {
    return [];
  }

  const rowsCandidate = payload.rows;
  if (!Array.isArray(rowsCandidate)) {
    return [];
  }
  return rowsCandidate.filter(isRecord) as Array<Record<string, unknown>>;
}

const fileApiBase =
  process.env.NEXT_PUBLIC_IFAY_API_BASE_URL || "http://127.0.0.1:8090";

function toFileUrl(pathValue: string): string {
  if (pathValue.startsWith("http://") || pathValue.startsWith("https://")) {
    return pathValue;
  }
  return `${fileApiBase}/files/serve?path=${encodeURIComponent(pathValue)}`;
}

function ImagePreview({ source }: { source: string }) {
  return (
    <div className="mt-3 space-y-2">
      <img
        src={source}
        alt="Payload preview"
        className="max-h-64 w-full rounded-xl border border-gray-200 object-contain dark:border-gray-700"
      />
      <a
        href={source}
        target="_blank"
        rel="noreferrer"
        className="inline-block rounded-lg border border-gray-300 px-3 py-1.5 text-xs font-medium text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
      >
        Open original media
      </a>
    </div>
  );
}

function AudioPreview({ source }: { source: string }) {
  return (
    <div className="mt-3 rounded-xl border border-gray-200 bg-gray-50 p-3 dark:border-gray-700 dark:bg-gray-900/30">
      <p className="text-xs font-medium text-gray-700 dark:text-gray-200">Audio Preview</p>
      <audio controls className="mt-2 w-full">
        <source src={source} />
      </audio>
    </div>
  );
}

function DocumentPreview({ source }: { source: string }) {
  return (
    <div className="mt-3 space-y-2 rounded-xl border border-gray-200 bg-gray-50 p-3 dark:border-gray-700 dark:bg-gray-900/30">
      <p className="text-xs font-medium text-gray-700 dark:text-gray-200">Document Preview</p>
      <a
        href={source}
        target="_blank"
        rel="noreferrer"
        className="inline-block rounded-lg border border-gray-300 px-3 py-1.5 text-xs font-medium text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
      >
        Open Document
      </a>
      <iframe
        title="Document Preview"
        src={source}
        className="h-72 w-full rounded-lg border border-gray-200 dark:border-gray-700"
      />
    </div>
  );
}

function TimeSeriesPreview({ points }: { points: TimeSeriesPoint[] }) {
  const min = Math.min(...points.map((point) => point.value));
  const max = Math.max(...points.map((point) => point.value));
  const range = max - min || 1;
  const width = 640;
  const height = 180;
  const normalized = points.map((point, idx) => {
    const x = points.length === 1 ? width / 2 : (idx / (points.length - 1)) * width;
    const y = height - ((point.value - min) / range) * height;
    return `${x},${y}`;
  });

  return (
    <div className="mt-3 rounded-xl border border-gray-200 bg-gray-50 p-3 dark:border-gray-700 dark:bg-gray-900/30">
      <p className="text-xs font-medium text-gray-700 dark:text-gray-200">Time-Series Preview</p>
      <div className="mt-2 overflow-x-auto">
        <svg viewBox={`0 0 ${width} ${height}`} className="h-44 min-w-[640px] w-full">
          <polyline
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            points={normalized.join(" ")}
            className="text-blue-600 dark:text-blue-400"
          />
        </svg>
      </div>
      <div className="mt-2 grid grid-cols-3 gap-2 text-[11px] text-gray-600 dark:text-gray-300">
        <span>Points: {points.length}</span>
        <span>Min: {min.toFixed(4)}</span>
        <span>Max: {max.toFixed(4)}</span>
      </div>
    </div>
  );
}

function TablePreview({ rows }: { rows: Array<Record<string, unknown>> }) {
  if (rows.length === 0) {
    return null;
  }

  const columns = Object.keys(rows[0]);
  if (columns.length === 0) {
    return null;
  }

  return (
    <div className="mt-3 overflow-auto rounded-xl border border-gray-200 dark:border-gray-700">
      <table className="min-w-full text-xs">
        <thead className="bg-gray-50 dark:bg-gray-900/30">
          <tr>
            {columns.map((column) => (
              <th
                key={column}
                className="px-2 py-1 text-left font-medium text-gray-600 dark:text-gray-300"
              >
                {column}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.slice(0, 20).map((row, rowIndex) => (
            <tr key={rowIndex} className="border-t border-gray-200 dark:border-gray-800">
              {columns.map((column) => (
                <td
                  key={`${rowIndex}-${column}`}
                  className="px-2 py-1 text-gray-700 dark:text-gray-200"
                >
                  {String(row[column] ?? "")}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function StructuredValue({ value, depth }: { value: unknown; depth: number }) {
  if (depth > 4) {
    return (
      <pre className="max-h-32 overflow-auto text-xs text-gray-700 dark:text-gray-200">
        {JSON.stringify(value, null, 2)}
      </pre>
    );
  }

  if (value == null) {
    return <span className="text-xs text-gray-500 dark:text-gray-400">—</span>;
  }

  if (typeof value === "string") {
    return <span className="break-all text-xs text-gray-800 dark:text-gray-100">{value}</span>;
  }

  if (typeof value === "number" || typeof value === "boolean") {
    return <span className="text-xs font-medium text-gray-800 dark:text-gray-100">{String(value)}</span>;
  }

  if (Array.isArray(value)) {
    if (value.length === 0) {
      return <span className="text-xs text-gray-500 dark:text-gray-400">[]</span>;
    }
    return (
      <ul className="list-disc space-y-1 pl-4">
        {value.map((item, idx) => (
          <li key={idx} className="text-xs text-gray-800 dark:text-gray-100">
            <StructuredValue value={normalizePayload(item)} depth={depth + 1} />
          </li>
        ))}
      </ul>
    );
  }

  if (isRecord(value)) {
    const entries = Object.entries(value);
    if (entries.length === 0) {
      return <span className="text-xs text-gray-500 dark:text-gray-400">{"{}"}</span>;
    }
    return (
      <div className="space-y-1">
        {entries.map(([key, nested]) => (
          <div key={key} className="grid grid-cols-[140px_minmax(0,1fr)] gap-2 text-xs">
            <span className="truncate text-gray-500 dark:text-gray-400">{key}</span>
            <div className="min-w-0">
              <StructuredValue value={normalizePayload(nested)} depth={depth + 1} />
            </div>
          </div>
        ))}
      </div>
    );
  }

  return <span className="text-xs text-gray-700 dark:text-gray-200">{String(value)}</span>;
}

function normalizePayload(value: unknown): unknown {
  if (typeof value === "string") {
    const parsed = tryParseJson(value);
    return parsed ?? value;
  }

  if (Array.isArray(value)) {
    return value.map((item) => normalizePayload(item));
  }

  if (isRecord(value)) {
    return Object.fromEntries(
      Object.entries(value).map(([key, nested]) => [key, normalizePayload(nested)]),
    );
  }

  return value;
}

function tryParseJson(text: string): unknown | null {
  const trimmed = text.trim();
  if (!trimmed) return null;
  const looksLikeJson =
    (trimmed.startsWith("{") && trimmed.endsWith("}")) ||
    (trimmed.startsWith("[") && trimmed.endsWith("]"));
  if (!looksLikeJson) return null;
  try {
    return JSON.parse(trimmed);
  } catch {
    return null;
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function DriftBadge({ direction }: { direction: string }) {
  const color =
    direction === "unchanged"
      ? "bg-green-100 text-green-700 dark:bg-green-900/30 dark:text-green-300"
      : direction === "increased"
        ? "bg-amber-100 text-amber-700 dark:bg-amber-900/30 dark:text-amber-300"
        : direction === "decreased"
          ? "bg-blue-100 text-blue-700 dark:bg-blue-900/30 dark:text-blue-300"
          : "bg-gray-100 text-gray-700 dark:bg-gray-900/30 dark:text-gray-300";

  return (
    <span className={`inline-block rounded-full px-2 py-0.5 text-xs font-medium ${color}`}>
      {direction}
    </span>
  );
}

function formatVal(v: unknown): string {
  if (v == null) return "—";
  if (typeof v === "number") return v.toFixed(6);
  if (typeof v === "string") return v;
  return JSON.stringify(v);
}
