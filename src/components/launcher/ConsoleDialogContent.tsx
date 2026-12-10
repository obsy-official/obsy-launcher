import {
  Terminal,
  AlertTriangle,
  Wrench,
  FolderOpen,
  ExternalLink,
  Cpu,
  X,
} from "lucide-react";
import { useState, useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import {
  DialogClose,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { globalLogs, subscribeLogs, type LogEntry } from "@/lib/logger";
import { invoke } from "@tauri-apps/api/core";

export interface CrashAction {
  kind: string;
  label: string;
  arg: string;
  hint: string;
}

export interface CrashDiag {
  hasCrashed: boolean;
  exitCode: number | null;
  reason: string;
  actions: CrashAction[];
}

const getActionIcon = (kind: string) => {
  switch (kind) {
    case "set-ram":
    case "install-java":
      return <Cpu className="h-3.5 w-3.5" />;
    case "open-folder":
      return <FolderOpen className="h-3.5 w-3.5" />;
    case "open-url":
      return <ExternalLink className="h-3.5 w-3.5" />;
    default:
      return <Wrench className="h-3.5 w-3.5" />;
  }
};

export const ConsoleDialogContent = ({
  crash,
  actionFeedback,
  onActionFeedback,
}: {
  crash: CrashDiag | null;
  actionFeedback: { message: string; failed: boolean } | null;
  onActionFeedback: (
    feedback: { message: string; failed: boolean } | null,
  ) => void;
}) => {
  const { t } = useTranslation();
  const [logs, setLogs] = useState<LogEntry[]>(() => [...globalLogs]);
  const [tab, setTab] = useState("logs");
  const [isApplying, setIsApplying] = useState(false);
  const scrollRef = useRef<HTMLDivElement>(null);
  const followLogs = useRef(true);

  useEffect(() => {
    setLogs([...globalLogs]);
    return subscribeLogs((newLogs) => {
      setLogs(newLogs);
    });
  }, []);

  useEffect(() => {
    const scroller = scrollRef.current;
    if (tab === "logs" && followLogs.current && scroller) {
      scroller.scrollTop = scroller.scrollHeight;
    }
  }, [logs, tab]);

  const handleApplyAction = async (action: CrashAction) => {
    try {
      setIsApplying(true);
      const res = await invoke<string>("apply_crash_action", {
        kind: action.kind,
        arg: action.arg,
      });
      onActionFeedback({
        message: res || t("crash.actionSuccess", { message: action.label }),
        failed: false,
      });
    } catch (error) {
      onActionFeedback({
        message: error ? String(error) : t("crash.actionFailed"),
        failed: true,
      });
    } finally {
      setIsApplying(false);
    }
  };

  return (
    <DialogContent
      showCloseButton={false}
      className="border-border bg-background h-[min(38rem,calc(100vh-3rem))] sm:max-w-[min(56rem,calc(100vw-2rem))]"
    >
      <DialogHeader className="flex-row items-center justify-between gap-3">
        <DialogTitle className="flex items-center gap-2">
          <Terminal aria-hidden="true" className="size-4" />
          {t("console.title")}
        </DialogTitle>
        <DialogClose
          render={
            <Button
              type="button"
              variant="ghost"
              size="icon-sm"
              aria-label={t("console.close")}
            />
          }
        >
          <X aria-hidden="true" />
        </DialogClose>
      </DialogHeader>

      <Tabs
        value={tab}
        onValueChange={(value) => {
          followLogs.current = true;
          setTab(value);
        }}
        className="min-h-0 min-w-0 flex-1"
      >
        <TabsList
          aria-label={t("console.title")}
          activateOnFocus
          variant="line"
          className="shrink-0"
        >
          <TabsTrigger value="logs">{t("console.journal")}</TabsTrigger>
          {crash && (
            <TabsTrigger value="diagnostics">
              <AlertTriangle aria-hidden="true" className="text-red-400" />
              {t("console.diagnostics")}
            </TabsTrigger>
          )}
        </TabsList>

        <TabsContent
          value="logs"
          ref={scrollRef}
          onScroll={(event) => {
            const { scrollHeight, scrollTop, clientHeight } =
              event.currentTarget;
            followLogs.current = scrollHeight - scrollTop - clientHeight <= 32;
          }}
          className="border-border/60 min-h-0 min-w-0 overflow-y-auto overscroll-contain rounded-lg border bg-black/80 p-3 font-mono text-xs leading-relaxed wrap-anywhere whitespace-pre-wrap select-text"
        >
          {logs.map((log) => (
            <div key={log.id} className="mb-1 last:mb-0">
              <span className="text-muted-foreground">[{log.timestamp}]</span>{" "}
              <span
                className={
                  log.type === "error"
                    ? "text-red-400"
                    : log.type === "warn"
                      ? "text-yellow-400"
                      : log.type === "info"
                        ? "text-blue-400"
                        : "text-foreground"
                }
              >
                {log.message}
              </span>
            </div>
          ))}
          {logs.length === 0 && (
            <p className="text-muted-foreground">{t("console.empty")}</p>
          )}
        </TabsContent>

        {crash && (
          <TabsContent
            value="diagnostics"
            className="border-border min-h-0 min-w-0 space-y-4 overflow-y-auto overscroll-contain rounded-lg border p-4 wrap-anywhere"
          >
            <div className="rounded-md border border-red-500/25 bg-red-500/10 p-3 text-sm">
              <div className="mb-2 flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
                <h3 className="font-semibold text-red-300">
                  {t("crash.detected")}
                </h3>
                {crash.exitCode != null && (
                  <span className="font-mono text-xs text-red-200">
                    {t("console.exitCode", { code: crash.exitCode })}
                  </span>
                )}
              </div>
              <p className="leading-relaxed whitespace-pre-wrap text-red-100 select-text">
                {crash.reason}
              </p>
            </div>

            {actionFeedback && (
              <p
                role={actionFeedback.failed ? "alert" : "status"}
                className={
                  actionFeedback.failed
                    ? "text-sm text-red-300"
                    : "text-sm text-emerald-300"
                }
              >
                {actionFeedback.message}
              </p>
            )}

            {crash.actions.length > 0 && (
              <div>
                <h3 className="mb-2 text-sm font-medium">
                  {t("crash.quickFixes")}
                </h3>
                <ul className="grid gap-2 sm:grid-cols-2">
                  {crash.actions.map((action) => (
                    <li
                      key={`${action.kind}-${action.arg}`}
                      className="min-w-0"
                    >
                      <Button
                        type="button"
                        variant="outline"
                        disabled={isApplying}
                        onClick={() => void handleApplyAction(action)}
                        className="h-auto min-h-9 w-full justify-start gap-2 py-1.5 text-left text-xs wrap-anywhere whitespace-normal"
                        title={action.hint}
                      >
                        {getActionIcon(action.kind)}
                        <span className="min-w-0">{action.label}</span>
                      </Button>
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </TabsContent>
        )}
      </Tabs>
    </DialogContent>
  );
};
