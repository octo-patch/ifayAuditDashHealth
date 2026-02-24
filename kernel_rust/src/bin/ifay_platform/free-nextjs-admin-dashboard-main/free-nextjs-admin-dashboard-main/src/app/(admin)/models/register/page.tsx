import type { Metadata } from "next";
import Link from "next/link";
import RegisterModelWizard from "@/components/platform/RegisterModelWizard";

export const metadata: Metadata = {
  title: "Register Model Wizard | Ifay Platform",
  description: "Register connector-backed models with validation, mapping, and runtime checks",
};

export default function RegisterModelPage() {
  return (
    <main className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold text-gray-900 dark:text-white">Register Model Wizard</h1>
          <p className="mt-1 text-sm text-gray-600 dark:text-gray-400">
            Create a connector-backed model registration using validated runtime and input mapping.
          </p>
        </div>
        <Link
          href="/models"
          className="rounded-xl border border-gray-300 px-3 py-2 text-sm font-medium text-gray-700 hover:bg-gray-100 dark:border-gray-700 dark:text-gray-200 dark:hover:bg-gray-800"
        >
          Back to Models
        </Link>
      </div>

      <RegisterModelWizard />
    </main>
  );
}
