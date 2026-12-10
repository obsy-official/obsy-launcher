import { Terminal } from "lucide-react";
import { lazy, Suspense, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Dialog, DialogTrigger } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { CrashDiag } from "./ConsoleDialogContent";

const ConsoleDialogContent = lazy(() =>
  import("./ConsoleDialogContent").then((mod) => ({
    default: mod.ConsoleDialogContent,
  })),
);

export const ConsoleDialog = () => {
  const { t } = useTranslation();
  const [diag, setDiag] = useState<CrashDiag | null>(null);
  const [open, setOpen] = useState(false);
  const [actionFeedback, setActionFeedback] = useState<{
    message: string;
    failed: boolean;
  } | null>(null);

  useEffect(() => {
    invoke<CrashDiag | null>("get_last_crash_diagnostics")
      .then((res) => {
        if (res && res.hasCrashed) {
          setDiag(res);
        }
      })
      .catch(() => {});

    const unlisten = listen<CrashDiag>(
      "minecraft-crash-diagnostic",
      (event) => {
        setDiag(event.payload);
        setActionFeedback(null);
      },
    );

    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  const crash = diag?.hasCrashed ? diag : null;

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        render={
          <Button
            variant="ghost"
            size="icon"
            className="relative h-9 w-9"
            aria-label={t("console.title")}
            title={t("console.title")}
          />
        }
      >
        <Terminal aria-hidden="true" className="size-4" />
        {crash && (
          <span
            aria-hidden="true"
            className="absolute top-1.5 right-1.5 size-2 rounded-full bg-red-500"
          />
        )}
      </DialogTrigger>
      {open && (
        <Suspense fallback={null}>
          <ConsoleDialogContent
            crash={crash}
            actionFeedback={actionFeedback}
            onActionFeedback={setActionFeedback}
          />
        </Suspense>
      )}
    </Dialog>
  );
};
