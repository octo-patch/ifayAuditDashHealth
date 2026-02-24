import type { Metadata } from "next";
import { defaultTenantId } from "@/lib/ifayApi";

export const metadata: Metadata = {
  title: "Integrations | IFAY Platform",
  description: "Endpoint references and integration guide",
};

const endpointRows = [
  { method: "GET", path: "/health", purpose: "Service status" },
  { method: "GET", path: "/dashboard/summary?tenant_id=...", purpose: "Dashboard counters and replay trust rate" },
  { method: "GET", path: "/models?tenant_id=...", purpose: "Model registry list" },
  { method: "GET", path: "/models/{model_id}/versions?tenant_id=...", purpose: "Model version history" },
  { method: "POST", path: "/models/register", purpose: "Register model snapshot" },
  { method: "POST", path: "/score", purpose: "Execute deterministic scoring" },
  { method: "GET", path: "/decisions?tenant_id=...", purpose: "Execution log list" },
  { method: "GET", path: "/decisions/{decision_id}?tenant_id=...", purpose: "Decision detail (rendered + raw)" },
  { method: "GET", path: "/replay/{decision_id}?tenant_id=...", purpose: "Deterministic replay verification" },
  { method: "GET", path: "/audit/{decision_id}?tenant_id=...", purpose: "Audit proof payload" },
];

const scoreExample = `curl -X POST http://127.0.0.1:8090/score \\
  -H "Content-Type: application/json" \\
  -d '{
    "tenant_id": "${defaultTenantId}",
    "model_id": "f4cd12932f322f3f0220ad7f9f1d6ddfdb87f6516a0f4490cc1bcfda0fd8ac16",
    "actor_id": "svc:triage-api",
    "actor_role": "clinical_service",
    "source_system": "ehr_triage_gateway",
    "request_id": "req-20260221-000184",
    "purpose_of_use": "acute_triage_risk_scoring",
    "patient_pseudonym": "ptn-8bf21",
    "encounter_id": "enc-2026-02-21-8831",
    "order_id": "ord-772941",
    "policy_version": "healthcare_audit_policy_v2",
    "consent_status": "documented",
    "reviewer_id": "qa-compliance-17",
    "inputs": {
      "age": 59,
      "heart_rate": 121,
      "spo2": 91,
      "consent": true
    }
  }'`;

const registerExternalRuntimeExample = `curl -X POST http://127.0.0.1:8090/models/register \\
  -H "Content-Type: application/json" \\
  -d '{
    "tenant_id": "${defaultTenantId}",
    "model_name": "clinicalbert_external",
    "execution_mode": "external",
    "runtime_target": "fastapi_transformers",
    "external_endpoint": "http://127.0.0.1:9000/infer",
    "timeout_ms": 8000,
    "max_retries": 2,
    "circuit_breaker_fail_threshold": 3,
    "circuit_breaker_cooldown_ms": 30000,
    "model_bytes_base64": "AAECAwQFBgc..."
  }'`;

const replayExample = `curl "http://127.0.0.1:8090/replay/<decision_id>?tenant_id=${defaultTenantId}"`;

export default function IntegrationsPage() {
  return (
    <div className="space-y-6">
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h1 className="text-xl font-semibold text-gray-900 dark:text-white">Integrations</h1>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
          Developer integration guide for IFAY platform APIs with tenant-scoped deterministic execution.
        </p>
      </div>

      <div className="overflow-hidden rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-white/[0.03]">
        <div className="overflow-x-auto">
          <table className="min-w-full text-sm">
            <thead className="bg-gray-50 dark:bg-gray-900/30">
              <tr className="text-left text-gray-600 dark:text-gray-300">
                <th className="px-4 py-3 font-medium">Method</th>
                <th className="px-4 py-3 font-medium">Path</th>
                <th className="px-4 py-3 font-medium">Purpose</th>
              </tr>
            </thead>
            <tbody>
              {endpointRows.map((row) => (
                <tr key={`${row.method}-${row.path}`} className="border-t border-gray-200 dark:border-gray-800">
                  <td className="px-4 py-3">
                    <span className="rounded-md bg-gray-100 px-2 py-1 text-xs font-semibold text-gray-700 dark:bg-gray-800 dark:text-gray-100">
                      {row.method}
                    </span>
                  </td>
                  <td className="px-4 py-3 font-mono text-xs">{row.path}</td>
                  <td className="px-4 py-3">{row.purpose}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>

      <CodeBlock title="Score Request Example" code={scoreExample} />
      <CodeBlock title="Register External Runtime Model Example" code={registerExternalRuntimeExample} />
      <CodeBlock title="Replay Request Example" code={replayExample} />

      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h2 className="text-base font-semibold text-gray-900 dark:text-white">Integration Notes</h2>
        <ul className="mt-3 list-disc space-y-2 pl-5 text-sm text-gray-700 dark:text-gray-300">
          <li>No API keys are required in this deployment mode.</li>
          <li>Use tenant_id on all tenant-scoped endpoints.</li>
          <li>Persist decision_id from /score to enable replay and audit workflows.</li>
          <li>Always pass actor and source_system fields to preserve trigger provenance.</li>
          <li>Always pass policy_version and consent_status to avoid partial compliance records.</li>
          <li>Use execution_mode and runtime_target to route per-model execution stacks.</li>
          <li>Runtime evidence is standardized on score/decision detail responses across stacks.</li>
          <li>Use /decisions/&lt;decision_id&gt; for dual-view payloads in product UI.</li>
        </ul>
      </div>
    </div>
  );
}

function CodeBlock({ title, code }: { title: string; code: string }) {
  return (
    <div className="rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-white/[0.03]">
      <div className="border-b border-gray-200 px-4 py-3 dark:border-gray-800">
        <h2 className="text-sm font-semibold text-gray-900 dark:text-white">{title}</h2>
      </div>
      <pre className="overflow-x-auto p-4 text-xs text-gray-800 dark:text-gray-100">{code}</pre>
    </div>
  );
}
