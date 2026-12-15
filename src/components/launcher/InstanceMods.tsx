import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Package, Puzzle, RotateCw, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { PluginSlot } from "@/components/addons/PluginSlot";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Switch } from "@/components/ui/switch";
import { useAddonSlots } from "@/lib/addons/registry";
import type { GameInstance, InstanceMod, ModDownload } from "@/state";

function ModIcon({ png }: { png: string | null }) {
  const [failedPng, setFailedPng] = useState<string | null>(null);
  return (
    <span className="bg-muted/40 grid size-8 shrink-0 place-items-center overflow-hidden rounded-md">
      {png && png !== failedPng ? (
        <img
          src={`data:image/png;base64,${png}`}
          alt=""
          width={32}
          height={32}
          loading="lazy"
          decoding="async"
          className="size-full object-contain"
          onError={() => setFailedPng(png)}
        />
      ) : (
        <Puzzle aria-hidden="true" className="text-muted-foreground size-4" />
      )}
    </span>
  );
}

export function InstanceMods({
  instance,
  busy,
  onOpenModrinthAddon,
}: {
  instance: GameInstance;
  busy: boolean;
  onOpenModrinthAddon: () => void;
}) {
  const { t } = useTranslation();
  const [mods, setMods] = useState<InstanceMod[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const [modToDelete, setModToDelete] = useState<InstanceMod | null>(null);
  const [deleteError, setDeleteError] = useState<string | null>(null);
  const [catalogRevision, setCatalogRevision] = useState(0);
  const refreshRequest = useRef(0);
  const refreshButton = useRef<HTMLButtonElement>(null);
  const cancelButton = useRef<HTMLButtonElement>(null);
  const deleteTrigger = useRef<HTMLButtonElement>(null);
  const slots = useAddonSlots("instance.mods");

  const refresh = useCallback(async () => {
    const request = ++refreshRequest.current;
    try {
      const result = await invoke<InstanceMod[]>("list_instance_mods", {
        instanceId: instance.id,
      });
      if (request === refreshRequest.current) {
        setMods(result);
        setError(null);
      }
    } catch (error) {
      if (request === refreshRequest.current) setError(String(error));
    }
  }, [instance.id]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const installMod = async (file: ModDownload) => {
    await invoke("install_instance_mod", { instanceId: instance.id, ...file });
    await refresh();
  };

  const toggleMod = async (mod: InstanceMod) => {
    setPending(true);
    try {
      await invoke("set_instance_mod_enabled", {
        instanceId: instance.id,
        filename: mod.filename,
        enabled: !mod.enabled,
      });
      await refresh();
    } catch (error) {
      setError(String(error));
    } finally {
      setPending(false);
    }
  };

  const deleteMod = async () => {
    if (!modToDelete || busy || pending) return;
    setPending(true);
    setDeleteError(null);
    try {
      await invoke("delete_instance_mod", {
        instanceId: instance.id,
        filename: modToDelete.filename,
        enabled: modToDelete.enabled,
      });
      setCatalogRevision((revision) => revision + 1);
      await refresh();
      setModToDelete(null);
    } catch (error) {
      setDeleteError(String(error));
    } finally {
      setPending(false);
    }
  };

  return (
    <section
      aria-labelledby="instance-mods-title"
      className="bg-card/70 rounded-2xl border"
    >
      <div className="flex flex-wrap items-center justify-between gap-3 border-b px-5 py-4">
        <h2
          id="instance-mods-title"
          className="flex items-center gap-2 text-base font-semibold"
        >
          <Puzzle aria-hidden="true" className="text-muted-foreground size-4" />
          {t("instances.mods")}
          {mods && (
            <span className="text-muted-foreground text-sm font-normal">
              {mods.length}
            </span>
          )}
        </h2>
        <div className="flex items-center gap-2">
          <Button
            ref={refreshButton}
            variant="ghost"
            size="icon"
            type="button"
            onClick={() => void refresh()}
            aria-label={t("instances.refreshMods")}
            title={t("instances.refreshMods")}
          >
            <RotateCw aria-hidden="true" />
          </Button>
          {instance.loader &&
            !busy &&
            (slots.length > 0 ? (
              <PluginSlot
                key={catalogRevision}
                name="instance.mods"
                instance={instance}
                installMod={installMod}
              />
            ) : (
              <Button
                type="button"
                variant="outline"
                onClick={onOpenModrinthAddon}
              >
                {t("instances.findModrinth")}
              </Button>
            ))}
        </div>
      </div>
      {error && (
        <p role="alert" className="px-5 py-3 text-sm break-words">
          {t("instances.modsError", { detail: error })}
        </p>
      )}
      {mods === null && !error && (
        <p className="text-muted-foreground px-5 py-5 text-sm">
          {t("instances.loadingMods")}
        </p>
      )}
      {mods?.length === 0 && (
        <div className="flex flex-col items-center gap-2 px-5 py-12 text-center">
          <Package
            aria-hidden="true"
            className="text-muted-foreground mb-1 size-7"
          />
          <p className="font-medium">{t("instances.emptyMods")}</p>
          <p className="text-muted-foreground max-w-sm text-sm">
            {t(
              instance.loader
                ? "instances.emptyModsHint"
                : "instances.vanillaModsHint",
            )}
          </p>
        </div>
      )}
      {mods && mods.length > 0 && (
        <ul className="divide-border divide-y">
          {mods.map((mod) => (
            <li
              key={`${mod.filename}:${mod.enabled}`}
              className="flex items-center justify-between gap-4 px-5 py-3 [contain-intrinsic-size:56px] [content-visibility:auto]"
            >
              <div className="flex min-w-0 items-center gap-3">
                <ModIcon png={mod.iconPng} />
                <span className="min-w-0 text-sm wrap-break-word">
                  {mod.filename}
                </span>
              </div>
              <div className="flex shrink-0 items-center gap-2">
                <Switch
                  aria-label={t("instances.modEnabled", { name: mod.filename })}
                  checked={mod.enabled}
                  disabled={busy || pending}
                  onCheckedChange={() => void toggleMod(mod)}
                />
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                  disabled={busy || pending}
                  aria-label={t("instances.deleteModNamed", {
                    name: mod.filename,
                  })}
                  title={t("instances.deleteMod")}
                  onClick={(event) => {
                    deleteTrigger.current = event.currentTarget;
                    setDeleteError(null);
                    setModToDelete(mod);
                  }}
                >
                  <Trash2 aria-hidden="true" />
                </Button>
              </div>
            </li>
          ))}
        </ul>
      )}
      <Dialog
        open={modToDelete !== null}
        onOpenChange={(open) => {
          if (!open && !pending) setModToDelete(null);
        }}
      >
        <DialogContent
          initialFocus={cancelButton}
          finalFocus={() =>
            deleteTrigger.current?.isConnected
              ? deleteTrigger.current
              : refreshButton.current
          }
          showCloseButton={false}
        >
          <DialogHeader>
            <DialogTitle>{t("instances.deleteMod")}</DialogTitle>
            <DialogDescription className="wrap-anywhere">
              {t("instances.confirmDeleteMod", { name: modToDelete?.filename })}
            </DialogDescription>
          </DialogHeader>
          {deleteError && (
            <p role="alert" className="text-sm break-words">
              {t("instances.deleteModError", { detail: deleteError })}
            </p>
          )}
          <DialogFooter>
            <DialogClose
              render={
                <Button
                  ref={cancelButton}
                  variant="outline"
                  disabled={pending}
                />
              }
            >
              {t("common.cancel")}
            </DialogClose>
            <Button
              type="button"
              variant="destructive"
              disabled={busy || pending}
              onClick={() => void deleteMod()}
            >
              {t("version.delete")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </section>
  );
}
