"use client";

import dynamic from "next/dynamic";
import type { ApexOptions } from "apexcharts";
import type {
  GovernanceRetentionSnapshotRecord,
  Phase3AnalyticsSnapshotRecord,
  Phase4OperationalSnapshotRecord,
  Phase6StressSnapshotRecord,
  ReproducibilityManifest,
} from "@/lib/ifayApi";

const ReactApexChart = dynamic(() => import("react-apexcharts"), { ssr: false });

type Props = {
  phase3: Phase3AnalyticsSnapshotRecord | null;
  phase4: Phase4OperationalSnapshotRecord | null;
  retention: GovernanceRetentionSnapshotRecord | null;
  phase6: Phase6StressSnapshotRecord | null;
  repro: ReproducibilityManifest | null;
};

function fmtPct(value: number | null | undefined): string {
  if (value == null || Number.isNaN(value)) return "—";
  return `${(value * 100).toFixed(1)}%`;
}

function fmtNum(value: number | null | undefined, digits = 3): string {
  if (value == null || Number.isNaN(value)) return "—";
  return value.toFixed(digits);
}

function monthLabel(ms: number): string {
  return new Date(ms).toLocaleDateString(undefined, { month: "short", year: "numeric" });
}

export default function AnalyticsVisuals({ phase3, phase4, retention, phase6, repro }: Props) {
  const monthly = phase3?.monthly_performance ?? [];
  const monthlyLabels = monthly.map((point) => monthLabel(point.month_start_ms));
  const trendSeries = [
    { name: "AUC", data: monthly.map((point) => point.auc ?? null) },
    { name: "Sensitivity", data: monthly.map((point) => point.sensitivity ?? null) },
    { name: "Specificity", data: monthly.map((point) => point.specificity ?? null) },
  ];

  const trendOptions: ApexOptions = {
    chart: { toolbar: { show: false }, animations: { speed: 300 } },
    xaxis: { categories: monthlyLabels },
    yaxis: { min: 0, max: 1, tickAmount: 5 },
    stroke: { width: 2, curve: "smooth" },
    dataLabels: { enabled: false },
    legend: { position: "top" },
    tooltip: { shared: true, intersect: false },
    noData: { text: "No phase 3 monthly data yet" },
  };

  const subgroupGaps = (() => {
    const rows = phase3?.subgroup_fairness ?? [];
    if (rows.length === 0) return { labels: [] as string[], auc: [] as number[], sens: [] as number[], spec: [] as number[] };
    const latestMonth = rows.reduce((max, item) => Math.max(max, item.month_start_ms), rows[0].month_start_ms);
    const latestRows = rows.filter((item) => item.month_start_ms === latestMonth);
    return {
      labels: latestRows.map((item) => item.subgroup),
      auc: latestRows.map((item) => item.auc_gap_vs_global ?? 0),
      sens: latestRows.map((item) => item.sensitivity_gap_vs_global ?? 0),
      spec: latestRows.map((item) => item.specificity_gap_vs_global ?? 0),
    };
  })();

  const gapOptions: ApexOptions = {
    chart: { type: "bar", toolbar: { show: false } },
    xaxis: { categories: subgroupGaps.labels },
    yaxis: { min: 0, max: 1, tickAmount: 5 },
    plotOptions: { bar: { horizontal: false, borderRadius: 6, columnWidth: "50%" } },
    dataLabels: { enabled: false },
    legend: { position: "top" },
    tooltip: { shared: true, intersect: false },
    noData: { text: "No subgroup fairness data yet" },
  };

  const retentionOptions: ApexOptions = {
    chart: { type: "bar", toolbar: { show: false } },
    xaxis: { categories: ["Decisions", "Outcomes", "Interventions", "Artifacts"] },
    plotOptions: { bar: { horizontal: false, borderRadius: 6, columnWidth: "50%" } },
    dataLabels: { enabled: false },
    legend: { position: "top" },
    noData: { text: "No retention snapshot yet" },
  };

  const stressOptions: ApexOptions = {
    chart: { type: "bar", toolbar: { show: false } },
    xaxis: { categories: ["Baseline AUC", "Missing Burst AUC", "Outlier AUC"] },
    yaxis: { min: 0, max: 1, tickAmount: 5 },
    plotOptions: { bar: { horizontal: false, borderRadius: 6, columnWidth: "55%" } },
    dataLabels: { enabled: false },
    noData: { text: "No stress snapshot yet" },
  };

  return (
    <div className="space-y-6">
      <section className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4" aria-label="Analytics summary cards">
        <KpiCard title="AUC (latest)" value={fmtNum(monthly.at(-1)?.auc)} />
        <KpiCard title="Alert Burden" value={phase4 ? `${phase4.alert_count}/${phase4.total_decisions}` : "—"} />
        <KpiCard title="Robustness Score" value={phase6 ? fmtNum(phase6.robustness_score, 2) : "—"} />
        <KpiCard title="Release Gate" value={phase6 ? (phase6.release_gate_pass ? "Pass" : "Fail") : "—"} />
      </section>

      <section id="performance-trends" className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]" aria-label="Monthly model performance trends">
        <h2 className="text-base font-semibold text-gray-900 dark:text-white">Monthly Performance Trends</h2>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
          Derived from analytics snapshots with native IFAY styling.
        </p>
        <div className="mt-4" role="img" aria-label="Line chart showing monthly AUC, sensitivity, and specificity">
          <ReactApexChart options={trendOptions} series={trendSeries} type="line" height={320} />
        </div>
      </section>

      <section className="grid gap-6 xl:grid-cols-2">
        <div id="fairness-gaps" className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]" aria-label="Subgroup fairness parity gaps">
          <h2 className="text-base font-semibold text-gray-900 dark:text-white">Subgroup Parity Gaps (Latest Month)</h2>
          <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">Absolute gap vs global by subgroup from Phase 3 fairness series.</p>
          <div className="mt-4" role="img" aria-label="Grouped bar chart of AUC, sensitivity, and specificity parity gaps by subgroup">
            <ReactApexChart
              options={gapOptions}
              series={[
                { name: "AUC Gap", data: subgroupGaps.auc },
                { name: "Sensitivity Gap", data: subgroupGaps.sens },
                { name: "Specificity Gap", data: subgroupGaps.spec },
              ]}
              type="bar"
              height={300}
            />
          </div>
        </div>

        <div id="retention" className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]" aria-label="Retention and expiration overview">
          <h2 className="text-base font-semibold text-gray-900 dark:text-white">Governance Retention Snapshot</h2>
          <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">Expired versus total records under current retention policy.</p>
          <div className="mt-4" role="img" aria-label="Bar chart of expired and total records by data type">
            <ReactApexChart
              options={retentionOptions}
              series={retention ? [
                {
                  name: "Expired",
                  data: [
                    retention.decisions_expired,
                    retention.outcomes_expired,
                    retention.interventions_expired,
                    retention.artifacts_expired,
                  ],
                },
                {
                  name: "Total",
                  data: [
                    retention.decisions_total,
                    retention.outcomes_total,
                    retention.interventions_total,
                    retention.artifacts_total,
                  ],
                },
              ] : []}
              type="bar"
              height={300}
            />
          </div>
        </div>
      </section>

      <section className="grid gap-6 xl:grid-cols-2">
        <div id="operational-signals" className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]" aria-label="Operational and causal metrics">
          <h2 className="text-base font-semibold text-gray-900 dark:text-white">Operational & Causal Signals</h2>
          <dl className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2 text-sm">
            <Metric label="Median Response Latency" value={phase4?.median_response_latency_ms != null ? `${phase4.median_response_latency_ms} ms` : "—"} />
            <Metric label="Overrides" value={phase4 ? String(phase4.override_count) : "—"} />
            <Metric label="Treated Positive Outcome" value={fmtPct(phase4?.treated_positive_outcome_rate)} />
            <Metric label="Untreated Positive Outcome" value={fmtPct(phase4?.untreated_positive_outcome_rate)} />
            <Metric label="Counterfactual FP Reduction" value={fmtPct(phase4?.counterfactual_fp_reduction_estimate)} />
            <Metric label="Horizon" value={phase4 ? `${Math.round(phase4.horizon_ms / 3600000)}h` : "—"} />
          </dl>
        </div>

        <div id="stress-utility" className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]" aria-label="Stress and utility metrics">
          <h2 className="text-base font-semibold text-gray-900 dark:text-white">Stress & Utility</h2>
          <div className="mt-4" role="img" aria-label="Bar chart comparing baseline, missing burst, and outlier AUC under stress scenarios">
            <ReactApexChart
              options={stressOptions}
              series={phase6 ? [{
                name: "AUC",
                data: [phase6.baseline_auc ?? 0, phase6.missing_burst_auc ?? 0, phase6.outlier_auc ?? 0],
              }] : []}
              type="bar"
              height={260}
            />
          </div>
          <dl className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2 text-sm">
            <Metric label="Baseline Net Benefit" value={fmtNum(phase6?.baseline_net_benefit, 4)} />
            <Metric label="Policy Shift Net Benefit" value={fmtNum(phase6?.policy_shift_net_benefit, 4)} />
            <Metric label="NNT" value={fmtNum(phase6?.baseline_nnt, 2)} />
            <Metric label="Time-to-Event Gain" value={phase6?.time_to_event_utility_gain_hours != null ? `${fmtNum(phase6.time_to_event_utility_gain_hours, 2)} h` : "—"} />
          </dl>
        </div>
      </section>

      <section id="reproducibility" className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]" aria-label="Reproducibility manifest">
        <h2 className="text-base font-semibold text-gray-900 dark:text-white">Reproducibility Manifest</h2>
        {!repro ? (
          <p className="mt-2 text-sm text-gray-500 dark:text-gray-400">No model manifest available yet.</p>
        ) : (
          <dl className="mt-3 grid gap-3 sm:grid-cols-2 text-sm">
            <Metric label="Model" value={repro.model_id} />
            <Metric label="Runtime" value={`${repro.execution_mode} · ${repro.runtime_target}`} />
            <Metric label="Replay Policy" value={repro.replay_policy} />
            <Metric label="Decisions Scored" value={String(repro.scored_decisions)} />
            <Metric label="Runtime Version" value={repro.latest_runtime_version ?? "—"} />
            <Metric label="Image Digest" value={repro.latest_runtime_image_digest ?? "—"} />
          </dl>
        )}
      </section>
    </div>
  );
}

function KpiCard({ title, value }: { title: string; value: string }) {
  return (
    <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
      <p className="text-sm text-gray-500 dark:text-gray-400">{title}</p>
      <p className="mt-2 text-2xl font-semibold text-gray-900 dark:text-white">{value}</p>
    </div>
  );
}

function Metric({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-xl border border-gray-200 bg-gray-50 p-3 dark:border-gray-800 dark:bg-gray-900/30">
      <dt className="text-xs text-gray-500 dark:text-gray-400">{label}</dt>
      <dd className="mt-1 break-words font-medium text-gray-900 dark:text-white">{value}</dd>
    </div>
  );
}
