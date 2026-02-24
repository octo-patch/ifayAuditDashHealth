"use client";
import { ThemeToggleButton } from "@/components/common/ThemeToggleButton";
import {
  getViewModeConfig,
  getViewModeEvents,
  updateViewMode,
  type ViewMode,
  type ViewModeChangeEvent,
} from "@/lib/ifayApi";
import { useSidebar } from "@/context/SidebarContext";
import Image from "next/image";
import Link from "next/link";
import React, { useEffect, useMemo, useState } from "react";
import platformLogo from "@/icons/health-temporal-audit-logo-transparent-clean.png";

const AppHeader: React.FC = () => {
  const [isApplicationMenuOpen, setApplicationMenuOpen] = useState(false);
  const { isMobileOpen, toggleSidebar, toggleMobileSidebar } = useSidebar();
  const [viewMode, setViewMode] = useState<ViewMode>("dev");
  const [pendingMode, setPendingMode] = useState<ViewMode>("dev");
  const [reason, setReason] = useState("Switching operational view mode");
  const [isSaving, setIsSaving] = useState(false);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [latestEvent, setLatestEvent] = useState<ViewModeChangeEvent | null>(null);

  const handleToggle = () => {
    if (window.innerWidth >= 1024) {
      toggleSidebar();
    } else {
      toggleMobileSidebar();
    }
  };

  const toggleApplicationMenu = () => {
    setApplicationMenuOpen(!isApplicationMenuOpen);
  };

  useEffect(() => {
    let mounted = true;
    const load = async () => {
      try {
        const [config, events] = await Promise.all([getViewModeConfig(), getViewModeEvents(1)]);
        if (!mounted) return;
        setViewMode(config.view_mode);
        setPendingMode(config.view_mode);
        setLatestEvent(events.items[0] || null);
      } catch {
        if (!mounted) return;
        setStatusMessage("Unable to load runtime mode from API");
      }
    };
    void load();
    return () => {
      mounted = false;
    };
  }, []);

  const modeLabel = useMemo(() => (viewMode === "safe" ? "Safe" : "Dev"), [viewMode]);

  const applyModeChange = async () => {
    if (!reason.trim()) {
      setStatusMessage("Reason is required to change mode");
      return;
    }
    setIsSaving(true);
    setStatusMessage(null);
    try {
      const updated = await updateViewMode({
        view_mode: pendingMode,
        actor: "ui_operator",
        reason: reason.trim(),
      });
      setViewMode(updated.view_mode);
      const events = await getViewModeEvents(1);
      setLatestEvent(events.items[0] || null);
      setStatusMessage(`Mode updated to ${updated.view_mode}`);
    } catch (error) {
      setStatusMessage(error instanceof Error ? error.message : "Failed to update mode");
    } finally {
      setIsSaving(false);
    }
  };

  return (
    <header className="sticky top-0 flex w-full bg-white border-gray-200 z-99999 dark:border-gray-800 dark:bg-gray-900 lg:border-b">
      <div className="flex flex-col items-center justify-between grow lg:flex-row lg:px-6">
        <div className="flex items-center justify-between w-full gap-2 px-3 py-3 border-b border-gray-200 dark:border-gray-800 sm:gap-4 lg:justify-normal lg:border-b-0 lg:px-0 lg:py-4">
          <button
            className="items-center justify-center w-10 h-10 text-gray-500 border-gray-200 rounded-lg z-99999 dark:border-gray-800 lg:flex dark:text-gray-400 lg:h-11 lg:w-11 lg:border"
            onClick={handleToggle}
            aria-label="Toggle Sidebar"
          >
            {isMobileOpen ? (
              <svg
                width="24"
                height="24"
                viewBox="0 0 24 24"
                fill="none"
                xmlns="http://www.w3.org/2000/svg"
              >
                <path
                  fillRule="evenodd"
                  clipRule="evenodd"
                  d="M6.21967 7.28131C5.92678 6.98841 5.92678 6.51354 6.21967 6.22065C6.51256 5.92775 6.98744 5.92775 7.28033 6.22065L11.999 10.9393L16.7176 6.22078C17.0105 5.92789 17.4854 5.92788 17.7782 6.22078C18.0711 6.51367 18.0711 6.98855 17.7782 7.28144L13.0597 12L17.7782 16.7186C18.0711 17.0115 18.0711 17.4863 17.7782 17.7792C17.4854 18.0721 17.0105 18.0721 16.7176 17.7792L11.999 13.0607L7.28033 17.7794C6.98744 18.0722 6.51256 18.0722 6.21967 17.7794C5.92678 17.4865 5.92678 17.0116 6.21967 16.7187L10.9384 12L6.21967 7.28131Z"
                  fill="currentColor"
                />
              </svg>
            ) : (
              <svg
                width="16"
                height="12"
                viewBox="0 0 16 12"
                fill="none"
                xmlns="http://www.w3.org/2000/svg"
              >
                <path
                  fillRule="evenodd"
                  clipRule="evenodd"
                  d="M0.583252 1C0.583252 0.585788 0.919038 0.25 1.33325 0.25H14.6666C15.0808 0.25 15.4166 0.585786 15.4166 1C15.4166 1.41421 15.0808 1.75 14.6666 1.75L1.33325 1.75C0.919038 1.75 0.583252 1.41422 0.583252 1ZM0.583252 11C0.583252 10.5858 0.919038 10.25 1.33325 10.25L14.6666 10.25C15.0808 10.25 15.4166 10.5858 15.4166 11C15.4166 11.4142 15.0808 11.75 14.6666 11.75L1.33325 11.75C0.919038 11.75 0.583252 11.4142 0.583252 11ZM1.33325 5.25C0.919038 5.25 0.583252 5.58579 0.583252 6C0.583252 6.41421 0.919038 6.75 1.33325 6.75L7.99992 6.75C8.41413 6.75 8.74992 6.41421 8.74992 6C8.74992 5.58579 8.41413 5.25 7.99992 5.25L1.33325 5.25Z"
                  fill="currentColor"
                />
              </svg>
            )}
            {/* Cross Icon */}
          </button>

          <Link href="/" className="lg:hidden">
            <Image
              width={154}
              height={32}
              src={platformLogo}
              alt="HealthTemporalAuditSystem"
            />
          </Link>

          <button
            onClick={toggleApplicationMenu}
            className="flex items-center justify-center w-10 h-10 text-gray-700 rounded-lg z-99999 hover:bg-gray-100 dark:text-gray-400 dark:hover:bg-gray-800 lg:hidden"
          >
            <svg
              width="24"
              height="24"
              viewBox="0 0 24 24"
              fill="none"
              xmlns="http://www.w3.org/2000/svg"
            >
              <path
                fillRule="evenodd"
                clipRule="evenodd"
                d="M5.99902 10.4951C6.82745 10.4951 7.49902 11.1667 7.49902 11.9951V12.0051C7.49902 12.8335 6.82745 13.5051 5.99902 13.5051C5.1706 13.5051 4.49902 12.8335 4.49902 12.0051V11.9951C4.49902 11.1667 5.1706 10.4951 5.99902 10.4951ZM17.999 10.4951C18.8275 10.4951 19.499 11.1667 19.499 11.9951V12.0051C19.499 12.8335 18.8275 13.5051 17.999 13.5051C17.1706 13.5051 16.499 12.8335 16.499 12.0051V11.9951C16.499 11.1667 17.1706 10.4951 17.999 10.4951ZM13.499 11.9951C13.499 11.1667 12.8275 10.4951 11.999 10.4951C11.1706 10.4951 10.499 11.1667 10.499 11.9951V12.0051C10.499 12.8335 11.1706 13.5051 11.999 13.5051C12.8275 13.5051 13.499 12.8335 13.499 12.0051V11.9951Z"
                fill="currentColor"
              />
            </svg>
          </button>

          <div className="hidden lg:flex items-center gap-3">
            <span className="rounded-full bg-green-100 px-3 py-1 text-xs font-medium text-green-700 dark:bg-green-900/30 dark:text-green-200">
              Deterministic Trust Active
            </span>
            <span
              className={`rounded-full px-3 py-1 text-xs font-medium ${
                viewMode === "safe"
                  ? "bg-amber-100 text-amber-700 dark:bg-amber-900/30 dark:text-amber-200"
                  : "bg-brand-100 text-brand-700 dark:bg-brand-900/30 dark:text-brand-200"
              }`}
            >
              View Mode: {modeLabel}
            </span>
          </div>
        </div>
        <div
          className={`${
            isApplicationMenuOpen ? "flex" : "hidden"
          } items-center justify-between w-full gap-4 px-5 py-4 lg:flex shadow-theme-md lg:justify-end lg:px-0 lg:shadow-none`}
        >
          <div className="flex flex-wrap items-center gap-2 2xsm:gap-3">
            <ThemeToggleButton />
            <span className="rounded-lg border border-gray-300 px-2 py-1 text-xs text-gray-700 dark:border-gray-700 dark:text-gray-200">
              {viewMode === "safe" ? "Safe projection active" : "Full forensic visibility"}
            </span>
            <select
              value={pendingMode}
              onChange={(event) => setPendingMode(event.target.value as ViewMode)}
              className="rounded-lg border border-gray-300 px-2 py-1 text-xs text-gray-700 dark:border-gray-700 dark:bg-gray-900 dark:text-gray-200"
            >
              <option value="dev">dev</option>
              <option value="safe">safe</option>
            </select>
            <input
              value={reason}
              onChange={(event) => setReason(event.target.value)}
              placeholder="reason"
              className="w-56 rounded-lg border border-gray-300 px-2 py-1 text-xs text-gray-700 dark:border-gray-700 dark:bg-gray-900 dark:text-gray-200"
            />
            <button
              type="button"
              onClick={applyModeChange}
              disabled={isSaving}
              className="rounded-lg bg-brand-600 px-2 py-1 text-xs font-medium text-white hover:bg-brand-700 disabled:cursor-not-allowed disabled:opacity-60"
            >
              {isSaving ? "Applying..." : "Apply Mode"}
            </button>
            {latestEvent && (
              <span className="rounded-lg border border-gray-300 px-2 py-1 text-[11px] text-gray-700 dark:border-gray-700 dark:text-gray-200">
                Last: {latestEvent.previous_mode}→{latestEvent.new_mode}
              </span>
            )}
            {statusMessage && (
              <span className="rounded-lg border border-gray-300 px-2 py-1 text-[11px] text-gray-700 dark:border-gray-700 dark:text-gray-200">
                {statusMessage}
              </span>
            )}
          </div>
        </div>
      </div>
    </header>
  );
};

export default AppHeader;
