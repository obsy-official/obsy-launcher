import { lazy, Suspense, useState } from "react";
import { Button } from "@/components/ui/button";
import { Dialog, DialogTrigger } from "@/components/ui/dialog";
import { useLauncherStore } from "@/state";
import { Settings } from "lucide-react";

const SettingsDialogContent = lazy(() =>
  import("./SettingsDialogContent").then((mod) => ({
    default: mod.SettingsDialogContent,
  })),
);

export const SettingsDialog = () => {
  const hasState = useLauncherStore((s) => s.state !== null);
  const [open, setOpen] = useState(false);

  if (!hasState) return null;

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        render={
          <Button
            variant="ghost"
            size="icon"
            className="text-muted-foreground hover:text-foreground"
          />
        }
      >
        <Settings className="h-5 w-5" />
      </DialogTrigger>
      {open && (
        <Suspense fallback={null}>
          <SettingsDialogContent />
        </Suspense>
      )}
    </Dialog>
  );
};
