import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Loader2, Plus } from "lucide-react";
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
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { useLauncherStore } from "@/state";

export interface CreateInstanceModalProps {
  onCreated: (id: string) => Promise<void>;
  availableMcVersions: string[];
}

export const CreateInstanceModal = ({
  onCreated,
  availableMcVersions,
}: CreateInstanceModalProps) => {
  const { t } = useTranslation();
  const fetchVersions = useLauncherStore((state) => state.fetchVersions);
  const [open, setOpen] = useState(false);

  const [newInstanceName, setNewInstanceName] = useState("");
  const [selectedBaseVersion, setSelectedBaseVersion] = useState("");
  const baseVersion = availableMcVersions.includes(selectedBaseVersion)
    ? selectedBaseVersion
    : availableMcVersions[0];
  const [selectedLoader, setSelectedLoader] = useState("vanilla");
  const [isCreating, setIsCreating] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleCreateInstance = async () => {
    const trimmed = newInstanceName.trim();
    if (!trimmed || !baseVersion || isCreating) return;

    setIsCreating(true);
    setError(null);
    try {
      const createdId = await invoke<string>("create_instance", {
        id:
          trimmed
            .toLowerCase()
            .replace(/[^a-z0-9]+/g, "-")
            .replace(/^-|-$/g, "")
            .slice(0, 60) || "instance",
        name: trimmed,
        baseVersion,
        loader: selectedLoader,
        loaderVersion: "latest",
        files: null,
      });

      await onCreated(createdId);
      void fetchVersions();
      setOpen(false);
      setNewInstanceName("");
    } catch (error) {
      setError(String(error));
    } finally {
      setIsCreating(false);
    }
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(value) => {
        if (!isCreating) {
          setOpen(value);
          if (!value) setError(null);
        }
      }}
    >
      <DialogTrigger
        render={
          <Button
            variant="outline"
            size="sm"
            title={t("version.createInstance")}
            className="hover:bg-primary/10 hover:text-primary transition-all hover:scale-105 active:scale-95"
          />
        }
      >
        <Plus aria-hidden="true" className="h-4 w-4" />
        {t("version.createInstance")}
      </DialogTrigger>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{t("version.createInstanceTitle")}</DialogTitle>
          <DialogDescription>
            {t("version.createInstanceDesc")}
          </DialogDescription>
        </DialogHeader>

        <div className="flex flex-col gap-4 py-2">
          <div className="flex flex-col gap-2">
            <Label htmlFor="instance-name">{t("version.instanceName")}</Label>
            <Input
              id="instance-name"
              placeholder={t("version.instanceNamePlaceholder")}
              value={newInstanceName}
              maxLength={100}
              onChange={(e) => setNewInstanceName(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && handleCreateInstance()}
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-2">
              <Label htmlFor="instance-version">
                {t("version.minecraftVersion")}
              </Label>
              <Select
                value={baseVersion}
                onValueChange={(val) => {
                  if (val) setSelectedBaseVersion(val as string);
                }}
              >
                <SelectTrigger id="instance-version" className="w-full">
                  <SelectValue placeholder={t("version.minecraftVersion")} />
                </SelectTrigger>
                <SelectContent className="max-h-60">
                  {availableMcVersions.map((ver) => (
                    <SelectItem key={ver} value={ver}>
                      {ver}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            <div className="flex flex-col gap-2">
              <Label htmlFor="instance-loader">{t("version.loader")}</Label>
              <Select
                value={selectedLoader}
                onValueChange={(val) => {
                  if (val) setSelectedLoader(val as string);
                }}
              >
                <SelectTrigger id="instance-loader" className="w-full">
                  <SelectValue>
                    {(val: string | null) => {
                      const map: Record<string, string> = {
                        fabric: "Fabric",
                        neoforge: "NeoForge",
                        forge: "Forge",
                        quilt: "Quilt",
                        vanilla: "Vanilla",
                      };
                      return map[val ?? "vanilla"] ?? "Vanilla";
                    }}
                  </SelectValue>
                </SelectTrigger>
                <SelectContent className="min-w-[200px]">
                  <SelectItem value="fabric">Fabric</SelectItem>
                  <SelectItem value="neoforge">NeoForge</SelectItem>
                  <SelectItem value="forge">Forge</SelectItem>
                  <SelectItem value="quilt">Quilt</SelectItem>
                  <SelectItem value="vanilla">Vanilla</SelectItem>
                </SelectContent>
              </Select>
            </div>
          </div>
        </div>

        {error && (
          <p role="alert" className="text-sm break-words">
            {t("instances.createError", { detail: error })}
          </p>
        )}
        <DialogFooter>
          <DialogClose
            render={<Button variant="outline" disabled={isCreating} />}
          >
            {t("common.cancel")}
          </DialogClose>
          <Button
            onClick={handleCreateInstance}
            disabled={isCreating || !newInstanceName.trim() || !baseVersion}
            className="gap-2"
          >
            {isCreating && <Loader2 className="h-4 w-4 animate-spin" />}
            {t("version.create")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
};
