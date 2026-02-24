import type { Metadata } from "next";
import DecisionDetailTabs from "@/components/platform/DecisionDetailTabs";
import { defaultTenantId, formatDateTime, getDecisionDetail } from "@/lib/ifayApi";

export const metadata: Metadata = {
  title: "Decision Detail | IFAY Platform",
  description: "Rendered metrics + technical metadata + raw JSON trace",
};

type PageProps = {
  params: Promise<{ decisionId: string }>;
};

export default async function DecisionDetailPage({ params }: PageProps) {
  const { decisionId } = await params;

  let detail: Awaited<ReturnType<typeof getDecisionDetail>> | null = null;
  let errorMessage: string | null = null;

  try {
    detail = await getDecisionDetail(defaultTenantId, decodeURIComponent(decisionId));
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : "Failed to load decision detail";
  }

  if (errorMessage) {
    return (
      <div className="rounded-2xl border border-red-200 bg-red-50 p-5 text-red-700 dark:border-red-800/40 dark:bg-red-900/20 dark:text-red-200">
        <h1 className="text-lg font-semibold">Decision detail unavailable</h1>
        <p className="mt-2 text-sm">{errorMessage}</p>
      </div>
    );
  }

  if (!detail) {
    return null;
  }

  return (
    <div className="space-y-6">
      <div className="rounded-2xl border border-gray-200 bg-white p-5 dark:border-gray-800 dark:bg-white/[0.03]">
        <h1 className="text-xl font-semibold text-gray-900 dark:text-white">Decision Detail</h1>
        <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
          Decision {detail.summary.decision_id} · {formatDateTime(detail.summary.timestamp_start)}
        </p>
      </div>
      <DecisionDetailTabs detail={detail} />
    </div>
  );
}
