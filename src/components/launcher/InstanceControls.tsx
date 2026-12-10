import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FolderOpen, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { useLauncherStore, type GameInstance } from "@/state";

interface InstanceActionProps {
  instance: GameInstance;
  busy: boolean;
  onDeleted: () => void;
}

export function DeleteInstanceButton({
  instance,
  busy,
  onDeleted,
  className,
}: InstanceActionProps & { className?: string }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function remove() {
    setDeleting(true);
    setError(null);
    try {
      await invoke("delete_instance", { versionId: instance.id });
      void useLauncherStore.getState().fetchState();
      setOpen(false);
      onDeleted();
    } catch (error) {
      setError(String(error));
    } finally {
      setDeleting(false);
    }
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(value) => {
        if (deleting) return;
        setError(null);
        setOpen(value);
      }}
    >
      <DialogTrigger
        render={
          <Button
            type="button"
            variant="ghost"
            size="icon"
            disabled={busy}
            className={className}
            aria-label={t("instances.deleteNamed", { name: instance.name })}
            title={t("version.deleteInstance")}
          />
        }
      >
        <Trash2 aria-hidden="true" />
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("version.deleteInstance")}</DialogTitle>
          <DialogDescription>
            {t("instances.confirmDelete", { name: instance.name })}
          </DialogDescription>
        </DialogHeader>
        {error && (
          <p role="alert" className="text-sm break-words">
            {error}
          </p>
        )}
        <DialogFooter>
          <DialogClose
            render={<Button variant="outline" disabled={deleting} />}
          >
            {t("common.cancel")}
          </DialogClose>
          <Button
            type="button"
            variant="destructive"
            disabled={busy || deleting}
            onClick={() => void remove()}
          >
            {t("version.delete")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

export function InstanceControls({
  instance,
  busy,
  onDeleted,
}: InstanceActionProps) {
  const { t } = useTranslation();
  const [folderError, setFolderError] = useState<string | null>(null);

  return (
    <div className="flex items-center gap-2">
      <Button
        type="button"
        variant="outline"
        size="icon"
        aria-label={t("version.openFolder")}
        title={t("version.openFolder")}
        onClick={() => {
          setFolderError(null);
          invoke("open_version_folder", { versionId: instance.id }).catch(
            (error) => setFolderError(String(error)),
          );
        }}
      >
        <FolderOpen aria-hidden="true" />
      </Button>
      <DeleteInstanceButton
        instance={instance}
        busy={busy}
        onDeleted={onDeleted}
      />
      {folderError && (
        <p role="alert" className="text-sm break-words">
          {folderError}
        </p>
      )}
    </div>
  );
}
