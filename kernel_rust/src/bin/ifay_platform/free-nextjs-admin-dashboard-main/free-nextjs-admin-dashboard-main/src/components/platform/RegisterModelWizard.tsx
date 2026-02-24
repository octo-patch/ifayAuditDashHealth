"use client";

import { useEffect, useMemo, useState } from "react";
import {
  defaultTenantId,
  getConnectorProfiles,
  getConnectorTemplates,
  registerModel,
  testConnector,
  validateConnector,
  type ConnectorProfileRecord,
  type ConnectorTemplate,
  type MappingProfile,
  type MappingRule,
  type MappingTransform,
  type RegisterModelResponse,
  type RuntimeTarget,
  type ExecutionMode,
  type ReplayPolicy,
  type RolloutStage,
  type ValidateConnectorResponse,
  type TestConnectorResponse,
} from "@/lib/ifayApi";

const transformOptions: MappingTransform[] = [
  "none",
  "to_string",
  "to_number",
  "to_integer",
  "to_boolean",
  "base64_encode",
];

export default function RegisterModelWizard() {
  const [step, setStep] = useState(1);
  const [templates, setTemplates] = useState<ConnectorTemplate[]>([]);
  const [profiles, setProfiles] = useState<ConnectorProfileRecord[]>([]);
  const [loadingTemplates, setLoadingTemplates] = useState(true);
  const [loadingProfiles, setLoadingProfiles] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [modelName, setModelName] = useState("");
  const [numericPrecision, setNumericPrecision] = useState(128);
  const [selectedTemplateId, setSelectedTemplateId] = useState("");
  const [runtimeTarget, setRuntimeTarget] = useState<RuntimeTarget>("fastapi_transformers");
  const [executionMode, setExecutionMode] = useState<ExecutionMode>("external");
  const [externalEndpoint, setExternalEndpoint] = useState("http://127.0.0.1:9001/infer");

  const [replayPolicy, setReplayPolicy] = useState<ReplayPolicy>("attested_only");
  const [rolloutStage, setRolloutStage] = useState<RolloutStage>("canary");
  const [canaryPercentage, setCanaryPercentage] = useState(10);
  const [rollbackEnabled, setRollbackEnabled] = useState(true);
  const [timeoutMs, setTimeoutMs] = useState(6000);
  const [maxRetries, setMaxRetries] = useState(2);
  const [failThreshold, setFailThreshold] = useState(3);
  const [cooldownMs, setCooldownMs] = useState(30000);

  const [connectorConfigText, setConnectorConfigText] = useState('{"timeout_ms": 6000}');
  const [sampleInputText, setSampleInputText] = useState('{"image_path": "C:/path/to/image.png"}');

  const [strictMode, setStrictMode] = useState(false);
  const [passthroughUnmapped, setPassthroughUnmapped] = useState(true);
  const [rules, setRules] = useState<MappingRule[]>([
    {
      source_path: "image_path",
      target_path: "image_path",
      required: true,
      transform: "none",
    },
  ]);

  const [validation, setValidation] = useState<ValidateConnectorResponse | null>(null);
  const [testResult, setTestResult] = useState<TestConnectorResponse | null>(null);
  const [validationBusy, setValidationBusy] = useState(false);
  const [testBusy, setTestBusy] = useState(false);
  const [registerBusy, setRegisterBusy] = useState(false);
  const [registerResult, setRegisterResult] = useState<RegisterModelResponse | null>(null);

  const selectedTemplate = useMemo(
    () => templates.find((template) => template.template_id === selectedTemplateId) ?? null,
    [templates, selectedTemplateId],
  );

  useEffect(() => {
    void (async () => {
      try {
        setLoadingTemplates(true);
        const response = await getConnectorTemplates();
        setTemplates(response.items);
        if (response.items.length > 0) {
          setSelectedTemplateId(response.items[0].template_id);
          setRuntimeTarget(response.items[0].runtime_target);
          setExecutionMode(response.items[0].execution_mode);
        }
      } catch (err) {
        setError(err instanceof Error ? err.message : "Failed to load connector templates");
      } finally {
        setLoadingTemplates(false);
      }
    })();
  }, []);

  useEffect(() => {
    void (async () => {
      try {
        setLoadingProfiles(true);
        const response = await getConnectorProfiles(defaultTenantId, undefined, 10);
        setProfiles(response.items);
      } catch {
        setProfiles([]);
      } finally {
        setLoadingProfiles(false);
      }
    })();
  }, []);

  useEffect(() => {
    if (!selectedTemplate) return;
    setRuntimeTarget(selectedTemplate.runtime_target);
    setExecutionMode(selectedTemplate.execution_mode);
    if (selectedTemplate.execution_mode !== "external") {
      setError("This wizard supports decoupled external runtime connectors only");
    }
  }, [selectedTemplate]);

  const mappingProfile: MappingProfile = {
    strict_mode: strictMode,
    passthrough_unmapped: passthroughUnmapped,
    rules,
  };

  function parseJsonOrThrow(text: string, field: string): unknown {
    try {
      return JSON.parse(text);
    } catch (err) {
      throw new Error(`${field} must be valid JSON (${err instanceof Error ? err.message : "parse error"})`);
    }
  }

  function commonPayload() {
    const connectorConfig = parseJsonOrThrow(connectorConfigText, "Connector config");
    const sampleInput = parseJsonOrThrow(sampleInputText, "Sample input");
    if (!selectedTemplateId) {
      throw new Error("Connector template is required");
    }
    if (executionMode === "external" && !externalEndpoint.trim()) {
      throw new Error("External endpoint is required for external execution");
    }

    return {
      tenant_id: defaultTenantId,
      connector_template_id: selectedTemplateId,
      runtime_target: runtimeTarget,
      execution_mode: executionMode,
      external_endpoint: externalEndpoint.trim() || undefined,
      connector_config: connectorConfig,
      mapping_profile: mappingProfile,
      sample_input: sampleInput,
    };
  }

  async function runValidate() {
    setError(null);
    setValidationBusy(true);
    try {
      const payload = commonPayload();
      const response = await validateConnector(payload);
      setValidation(response);
      if (response.valid) {
        setStep(Math.max(step, 4));
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Validation failed");
    } finally {
      setValidationBusy(false);
    }
  }

  async function runTest() {
    setError(null);
    setTestBusy(true);
    try {
      const payload = commonPayload();
      const response = await testConnector(payload);
      setTestResult(response);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Connector test failed");
    } finally {
      setTestBusy(false);
    }
  }

  async function runRegister() {
    setError(null);
    setRegisterBusy(true);
    setRegisterResult(null);
    try {
      const connectorConfig = parseJsonOrThrow(connectorConfigText, "Connector config");
      if (!externalEndpoint.trim()) {
        throw new Error("External endpoint is required");
      }

      const payload = {
        tenant_id: defaultTenantId,
        model_name: modelName.trim() || undefined,
        numeric_precision_digits: numericPrecision,
        execution_mode: executionMode,
        runtime_target: runtimeTarget,
        external_endpoint: externalEndpoint.trim() || undefined,
        replay_policy: replayPolicy,
        rollout_stage: rolloutStage,
        canary_percentage: canaryPercentage,
        rollback_enabled: rollbackEnabled,
        timeout_ms: timeoutMs,
        max_retries: maxRetries,
        circuit_breaker_fail_threshold: failThreshold,
        circuit_breaker_cooldown_ms: cooldownMs,
        connector_template_id: selectedTemplateId,
        connector_config: connectorConfig,
        mapping_profile: mappingProfile,
      };

      const response = await registerModel(payload);
      setRegisterResult(response);
      setStep(5);
      const profileRefresh = await getConnectorProfiles(defaultTenantId, undefined, 10);
      setProfiles(profileRefresh.items);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Model registration failed");
    } finally {
      setRegisterBusy(false);
    }
  }

  function updateRule(index: number, patch: Partial<MappingRule>) {
    setRules((prev) => prev.map((rule, i) => (i === index ? { ...rule, ...patch } : rule)));
  }

  function addRule() {
    setRules((prev) => [
      ...prev,
      {
        source_path: "",
        target_path: "",
        required: false,
        transform: "none",
      },
    ]);
  }

  function removeRule(index: number) {
    setRules((prev) => prev.filter((_, i) => i !== index));
  }

  function applySuggestedMapping() {
    if (!validation?.suggested_mapping_profile) {
      setError("Run validation with sample input first to generate mapping suggestions");
      return;
    }
    setStrictMode(validation.suggested_mapping_profile.strict_mode);
    setPassthroughUnmapped(validation.suggested_mapping_profile.passthrough_unmapped);
    setRules(validation.suggested_mapping_profile.rules);
    setError(null);
  }

  return (
    <div className="space-y-6">
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h1 className="text-xl font-semibold text-gray-800 dark:text-white/90">Register Model Wizard</h1>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
          Connector-based model registration with mapping validation and runtime test.
        </p>
        <div className="mt-4 grid grid-cols-2 gap-2 text-xs sm:grid-cols-5">
          {["Connector", "Runtime", "Mapping", "Validate/Test", "Register"].map((label, index) => {
            const current = index + 1;
            const active = step >= current;
            return (
              <div
                key={label}
                className={`rounded-lg border px-3 py-2 text-center font-medium ${
                  active
                    ? "border-brand-300 bg-brand-50 text-brand-700 dark:border-brand-800 dark:bg-brand-900/30 dark:text-brand-200"
                    : "border-gray-200 bg-gray-50 text-gray-500 dark:border-gray-800 dark:bg-gray-900/30 dark:text-gray-400"
                }`}
              >
                {current}. {label}
              </div>
            );
          })}
        </div>
      </div>

      {error && (
        <div className="rounded-xl border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-700 dark:border-red-800/40 dark:bg-red-900/20 dark:text-red-200">
          {error}
        </div>
      )}

      <section className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h2 className="text-base font-semibold text-gray-900 dark:text-white">1) Connector Selection</h2>
        {loadingTemplates ? (
          <p className="mt-3 text-sm text-gray-500 dark:text-gray-400">Loading connector templates...</p>
        ) : (
          <div className="mt-4 space-y-3">
            <label className="block text-sm">
              <span className="mb-1 block text-gray-600 dark:text-gray-300">Connector template</span>
              <select
                value={selectedTemplateId}
                onChange={(event) => setSelectedTemplateId(event.target.value)}
                className="w-full rounded-xl border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900"
              >
                {templates.map((template) => (
                  <option key={template.template_id} value={template.template_id}>
                    {template.display_name} ({template.runtime_target})
                  </option>
                ))}
              </select>
            </label>
            {selectedTemplate && (
              <div className="rounded-xl border border-gray-200 bg-gray-50 p-3 text-sm dark:border-gray-800 dark:bg-gray-900/30">
                <p><strong>Execution:</strong> {selectedTemplate.execution_mode}</p>
                <p><strong>Runtime target:</strong> {selectedTemplate.runtime_target}</p>
                <p><strong>Required config fields:</strong> {selectedTemplate.required_config_fields.join(", ") || "none"}</p>
              </div>
            )}
          </div>
        )}
      </section>

      <section className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h2 className="text-base font-semibold text-gray-900 dark:text-white">2) Runtime Configuration</h2>
        <div className="mt-4 grid gap-3 md:grid-cols-2">
          <TextInput label="Model name" value={modelName} onChange={setModelName} />
          <NumberInput label="Numeric precision" value={numericPrecision} onChange={setNumericPrecision} min={32} max={512} />
          <TextInput label="External endpoint" value={externalEndpoint} onChange={setExternalEndpoint} disabled={executionMode !== "external"} />
          <SelectInput
            label="Replay policy"
            value={replayPolicy}
            onChange={(value) => setReplayPolicy(value as ReplayPolicy)}
            options={["replayable", "attested_only"]}
          />
          <SelectInput
            label="Rollout stage"
            value={rolloutStage}
            onChange={(value) => setRolloutStage(value as RolloutStage)}
            options={["shadow", "canary", "full_cutover"]}
          />
          <NumberInput label="Canary percentage" value={canaryPercentage} onChange={setCanaryPercentage} min={0} max={100} />
          <NumberInput label="Timeout ms" value={timeoutMs} onChange={setTimeoutMs} min={500} max={60000} />
          <NumberInput label="Max retries" value={maxRetries} onChange={setMaxRetries} min={0} max={5} />
          <NumberInput label="Circuit fail threshold" value={failThreshold} onChange={setFailThreshold} min={1} max={20} />
          <NumberInput label="Circuit cooldown ms" value={cooldownMs} onChange={setCooldownMs} min={1000} max={300000} />
          <label className="flex items-center gap-2 text-sm text-gray-700 dark:text-gray-300">
            <input type="checkbox" checked={rollbackEnabled} onChange={(event) => setRollbackEnabled(event.target.checked)} />
            Rollback enabled
          </label>
        </div>

        <div className="mt-5 rounded-xl border border-blue-200 bg-blue-50 p-3 text-sm text-blue-900 dark:border-blue-900/40 dark:bg-blue-900/20 dark:text-blue-100">
          Decoupled mode: model artifacts are not uploaded here. Register an external inference endpoint and map input payloads so IFAY can monitor, audit, and analyze predictions.
        </div>

        <div className="mt-4">
          <TextareaInput
            label="Connector config JSON"
            value={connectorConfigText}
            onChange={setConnectorConfigText}
            rows={6}
          />
        </div>
      </section>

      <section className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h2 className="text-base font-semibold text-gray-900 dark:text-white">3) Input Mapping Profile</h2>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
          Use sample input + validation to auto-suggest mappings for arbitrary payload shapes.
        </p>
        <div className="mt-3 flex flex-wrap gap-4 text-sm">
          <label className="flex items-center gap-2">
            <input type="checkbox" checked={strictMode} onChange={(event) => setStrictMode(event.target.checked)} />
            Strict mode
          </label>
          <label className="flex items-center gap-2">
            <input
              type="checkbox"
              checked={passthroughUnmapped}
              onChange={(event) => setPassthroughUnmapped(event.target.checked)}
            />
            Passthrough unmapped
          </label>
        </div>

        <div className="mt-3 flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => void runValidate()}
            disabled={validationBusy}
            className="rounded-xl border border-brand-300 px-3 py-2 text-sm font-medium text-brand-700 hover:bg-brand-50 disabled:opacity-60 dark:border-brand-700 dark:text-brand-200 dark:hover:bg-brand-900/20"
          >
            {validationBusy ? "Generating suggestions..." : "Generate mapping suggestion"}
          </button>
          <button
            type="button"
            onClick={applySuggestedMapping}
            disabled={!validation?.suggested_mapping_profile || validation.suggested_mapping_profile.rules.length === 0}
            className="rounded-xl border border-gray-300 px-3 py-2 text-sm font-medium text-gray-700 hover:bg-gray-100 disabled:opacity-50 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Apply suggested mapping
          </button>
        </div>

        {validation?.suggested_mapping_profile && (
          <div className="mt-3 rounded-xl border border-blue-200 bg-blue-50 p-3 text-sm text-blue-900 dark:border-blue-900/30 dark:bg-blue-900/20 dark:text-blue-100">
            <p className="font-medium">Suggested rules: {validation.suggested_mapping_profile.rules.length}</p>
            <p className="mt-1">Detected input paths: {validation.detected_input_paths.length}</p>
          </div>
        )}

        <div className="mt-4 space-y-3">
          {rules.map((rule, index) => (
            <div key={`${index}-${rule.target_path}`} className="grid gap-2 rounded-xl border border-gray-200 p-3 dark:border-gray-800 md:grid-cols-5">
              <input
                value={rule.source_path}
                onChange={(event) => updateRule(index, { source_path: event.target.value })}
                placeholder="source_path"
                className="rounded-lg border border-gray-300 bg-white px-2 py-1.5 text-sm dark:border-gray-700 dark:bg-gray-900"
              />
              <input
                value={rule.target_path}
                onChange={(event) => updateRule(index, { target_path: event.target.value })}
                placeholder="target_path"
                className="rounded-lg border border-gray-300 bg-white px-2 py-1.5 text-sm dark:border-gray-700 dark:bg-gray-900"
              />
              <select
                value={rule.transform}
                onChange={(event) => updateRule(index, { transform: event.target.value as MappingTransform })}
                className="rounded-lg border border-gray-300 bg-white px-2 py-1.5 text-sm dark:border-gray-700 dark:bg-gray-900"
              >
                {transformOptions.map((transform) => (
                  <option key={transform} value={transform}>{transform}</option>
                ))}
              </select>
              <label className="flex items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={rule.required}
                  onChange={(event) => updateRule(index, { required: event.target.checked })}
                />
                required
              </label>
              <button
                type="button"
                onClick={() => removeRule(index)}
                className="rounded-lg border border-red-300 px-2 py-1.5 text-sm text-red-700 hover:bg-red-50 dark:border-red-900/40 dark:text-red-300 dark:hover:bg-red-900/20"
              >
                Remove
              </button>
            </div>
          ))}
          <button
            type="button"
            onClick={addRule}
            className="rounded-lg border border-gray-300 px-3 py-2 text-sm text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            Add mapping rule
          </button>
        </div>

        <div className="mt-4">
          <TextareaInput label="Sample input JSON" value={sampleInputText} onChange={setSampleInputText} rows={6} />
        </div>
      </section>

      <section className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h2 className="text-base font-semibold text-gray-900 dark:text-white">4) Validate and Test Connector</h2>
        <div className="mt-3 flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => void runValidate()}
            disabled={validationBusy}
            className="rounded-xl bg-brand-600 px-4 py-2 text-sm font-medium text-white hover:bg-brand-700 disabled:opacity-60"
          >
            {validationBusy ? "Validating..." : "Run validation"}
          </button>
          <button
            type="button"
            onClick={() => void runTest()}
            disabled={testBusy}
            className="rounded-xl border border-gray-300 px-4 py-2 text-sm font-medium text-gray-700 hover:bg-gray-100 disabled:opacity-60 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
          >
            {testBusy ? "Testing..." : "Run connector test"}
          </button>
        </div>

        {validation && (
          <div className="mt-4 rounded-xl border border-gray-200 p-3 text-sm dark:border-gray-800">
            <p className="font-medium text-gray-900 dark:text-white">Validation: {validation.valid ? "Passed" : "Failed"}</p>
            <p className="mt-1 text-gray-600 dark:text-gray-300">
              Runtime contract required: {validation.contract_required_paths.join(", ") || "none"}
            </p>
            <p className="text-gray-600 dark:text-gray-300">
              Runtime contract optional: {validation.contract_optional_paths.join(", ") || "none"}
            </p>
            {validation.errors.length > 0 && (
              <ul className="mt-2 list-disc space-y-1 pl-5 text-red-700 dark:text-red-300">
                {validation.errors.map((item) => <li key={item}>{item}</li>)}
              </ul>
            )}
            {validation.warnings.length > 0 && (
              <ul className="mt-2 list-disc space-y-1 pl-5 text-amber-700 dark:text-amber-300">
                {validation.warnings.map((item) => <li key={item}>{item}</li>)}
              </ul>
            )}
            {validation.detected_input_paths.length > 0 && (
              <div className="mt-2 text-xs text-gray-600 dark:text-gray-300">
                Detected input paths: {validation.detected_input_paths.slice(0, 10).join(", ")}
                {validation.detected_input_paths.length > 10 ? " ..." : ""}
              </div>
            )}
          </div>
        )}

        {testResult && (
          <div className="mt-4 rounded-xl border border-gray-200 p-3 text-sm dark:border-gray-800">
            <p className="font-medium text-gray-900 dark:text-white">Test: {testResult.valid ? "Passed" : "Failed"}</p>
            <p className="mt-1">Health check: {testResult.health_check_ok ? "ok" : "failed"} ({testResult.health_check_status_code ?? "n/a"})</p>
            <p>Infer test: {testResult.infer_test_ok ? "ok" : "failed"} ({testResult.infer_status_code ?? "n/a"})</p>
            {testResult.diagnostics.length > 0 && (
              <ul className="mt-2 list-disc space-y-1 pl-5 text-gray-600 dark:text-gray-300">
                {testResult.diagnostics.map((item) => <li key={item}>{item}</li>)}
              </ul>
            )}
          </div>
        )}
      </section>

      <section className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h2 className="text-base font-semibold text-gray-900 dark:text-white">5) Register Model</h2>
        <button
          type="button"
          onClick={() => void runRegister()}
          disabled={registerBusy}
          className="mt-3 rounded-xl bg-green-600 px-4 py-2 text-sm font-medium text-white hover:bg-green-700 disabled:opacity-60"
        >
          {registerBusy ? "Registering..." : "Register model"}
        </button>

        {registerResult && (
          <div className="mt-4 rounded-xl border border-green-200 bg-green-50 p-3 text-sm text-green-800 dark:border-green-900/40 dark:bg-green-900/20 dark:text-green-200">
            <p className="font-semibold">Model registered successfully</p>
            <p className="mt-1">Model ID: {registerResult.model_id}</p>
            <p>Runtime: {registerResult.execution_mode} · {registerResult.runtime_target}</p>
            <p>Connector template: {registerResult.connector_template_id ?? "none"}</p>
            <p>Mapping rules: {registerResult.mapping_rules_count}</p>
          </div>
        )}
      </section>

      <section className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h2 className="text-base font-semibold text-gray-900 dark:text-white">Recent Connector Profiles</h2>
        {loadingProfiles ? (
          <p className="mt-2 text-sm text-gray-500 dark:text-gray-400">Loading connector profiles...</p>
        ) : profiles.length === 0 ? (
          <p className="mt-2 text-sm text-gray-500 dark:text-gray-400">No connector profiles found for this tenant.</p>
        ) : (
          <div className="mt-3 overflow-x-auto">
            <table className="min-w-full text-sm">
              <thead className="bg-gray-50 dark:bg-gray-900/30">
                <tr className="text-left text-gray-600 dark:text-gray-300">
                  <th className="px-3 py-2 font-medium">Profile</th>
                  <th className="px-3 py-2 font-medium">Model</th>
                  <th className="px-3 py-2 font-medium">Template</th>
                  <th className="px-3 py-2 font-medium">Runtime</th>
                </tr>
              </thead>
              <tbody>
                {profiles.map((profile) => (
                  <tr key={profile.profile_id} className="border-t border-gray-200 dark:border-gray-800">
                    <td className="px-3 py-2 font-mono text-xs">{profile.profile_id.slice(0, 10)}...</td>
                    <td className="px-3 py-2 font-mono text-xs">{profile.model_id.slice(0, 12)}...</td>
                    <td className="px-3 py-2 text-xs">{profile.connector_template_id}</td>
                    <td className="px-3 py-2 text-xs">{profile.execution_mode} · {profile.runtime_target}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}

function TextInput({
  label,
  value,
  onChange,
  disabled,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  disabled?: boolean;
}) {
  return (
    <label className="block text-sm">
      <span className="mb-1 block text-gray-600 dark:text-gray-300">{label}</span>
      <input
        value={value}
        onChange={(event) => onChange(event.target.value)}
        disabled={disabled}
        className="w-full rounded-xl border border-gray-300 bg-white px-3 py-2 disabled:opacity-60 dark:border-gray-700 dark:bg-gray-900"
      />
    </label>
  );
}

function NumberInput({
  label,
  value,
  onChange,
  min,
  max,
}: {
  label: string;
  value: number;
  onChange: (value: number) => void;
  min?: number;
  max?: number;
}) {
  return (
    <label className="block text-sm">
      <span className="mb-1 block text-gray-600 dark:text-gray-300">{label}</span>
      <input
        type="number"
        value={value}
        min={min}
        max={max}
        onChange={(event) => onChange(Number(event.target.value))}
        className="w-full rounded-xl border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900"
      />
    </label>
  );
}

function SelectInput({
  label,
  value,
  onChange,
  options,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  options: string[];
}) {
  return (
    <label className="block text-sm">
      <span className="mb-1 block text-gray-600 dark:text-gray-300">{label}</span>
      <select
        value={value}
        onChange={(event) => onChange(event.target.value)}
        className="w-full rounded-xl border border-gray-300 bg-white px-3 py-2 dark:border-gray-700 dark:bg-gray-900"
      >
        {options.map((option) => (
          <option key={option} value={option}>{option}</option>
        ))}
      </select>
    </label>
  );
}

function TextareaInput({
  label,
  value,
  onChange,
  rows,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  rows?: number;
}) {
  return (
    <label className="block text-sm">
      <span className="mb-1 block text-gray-600 dark:text-gray-300">{label}</span>
      <textarea
        value={value}
        onChange={(event) => onChange(event.target.value)}
        rows={rows ?? 4}
        className="w-full rounded-xl border border-gray-300 bg-white px-3 py-2 font-mono text-xs dark:border-gray-700 dark:bg-gray-900"
      />
    </label>
  );
}
