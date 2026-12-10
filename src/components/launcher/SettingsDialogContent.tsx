import { useEffect, useState } from "react";
import {
  DialogContent,
  DialogHeader,
  DialogTitle,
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
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useLauncherStore } from "@/state";
import { getVersion } from "@tauri-apps/api/app";
import { Zap, Cpu, Clock } from "lucide-react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";

export const SettingsDialogContent = () => {
  const state = useLauncherStore((s) => s.state);
  const startupTimeMs = useLauncherStore((s) => s.startupTimeMs);
  const appMemoryMb = useLauncherStore((s) => s.appMemoryMb);
  const { updateState, fetchVersions, fetchAppMemory } =
    useLauncherStore.getState();
  const { t } = useTranslation();
  const [appVersion, setAppVersion] = useState<string>("0.1.7");
  const [totalPlaytime, setTotalPlaytime] = useState<string | null>(null);

  useEffect(() => {
    fetchAppMemory();
    const interval = setInterval(() => {
      if (!document.hidden) {
        fetchAppMemory();
      }
    }, 5000);

    getVersion()
      .then((ver) => setAppVersion(ver))
      .catch(() => {});

    invoke<{ formattedTotal: string; totalSeconds: number }>(
      "get_playtime_summary",
    )
      .then((res) => {
        if (res && res.totalSeconds > 0) {
          setTotalPlaytime(res.formattedTotal);
        }
      })
      .catch(() => {});

    return () => clearInterval(interval);
  }, [fetchAppMemory]);

  if (!state) return null;

  return (
    <DialogContent className="sm:max-w-[500px]">
      <DialogHeader>
        <DialogTitle>{t("settings.title")}</DialogTitle>
      </DialogHeader>
      <Tabs defaultValue="game" className="w-full">
        <TabsList className="grid w-full grid-cols-3">
          <TabsTrigger value="game">{t("settings.game")}</TabsTrigger>
          <TabsTrigger value="window">{t("settings.window")}</TabsTrigger>
          <TabsTrigger value="versions">{t("settings.versions")}</TabsTrigger>
        </TabsList>

        <TabsContent value="game" className="flex flex-col gap-4 py-4">
          <div className="flex items-center justify-between">
            <Label
              htmlFor="auto-memory"
              className="flex flex-col items-start gap-1"
            >
              <span>{t("settings.autoMemory")}</span>
            </Label>
            <Switch
              id="auto-memory"
              checked={state.autoMemory}
              onCheckedChange={(checked) =>
                updateState({ ...state, autoMemory: checked })
              }
            />
          </div>

          <div className="flex flex-col gap-2">
            <div className="flex justify-between">
              <Label>{t("settings.memory")}</Label>
              <span className="text-muted-foreground text-sm">
                {state.memoryAmount} MB
              </span>
            </div>
            <Slider
              disabled={state.autoMemory}
              value={[state.memoryAmount]}
              max={16384}
              min={512}
              step={512}
              onValueChange={(val: number | readonly number[]) =>
                updateState({
                  ...state,
                  memoryAmount: Array.isArray(val) ? val[0] : val,
                })
              }
            />
          </div>

          <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between">
              <Label>{t("settings.jvmArgs")}</Label>
              <button
                type="button"
                onClick={() =>
                  updateState({
                    ...state,
                    jvmArguments:
                      "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:+AlwaysPreTouch -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1ReservePercent=20 -XX:G1HeapRegionSize=8M",
                  })
                }
                className="text-primary cursor-pointer text-xs hover:underline"
              >
                {t("settings.applyAikar")}
              </button>
            </div>
            <Input
              value={state.jvmArguments}
              onChange={(e) =>
                updateState({
                  ...state,
                  jvmArguments: e.target.value,
                })
              }
              placeholder="-XX:+UseG1GC -XX:+ParallelRefProcEnabled ..."
            />
            <p className="text-muted-foreground text-[11px]">
              {t("settings.aikarHint")}
            </p>
          </div>

          <div className="flex flex-col gap-2">
            <Label>{t("settings.javaPath") || "Java Path"}</Label>
            <Input
              value={state.javaPath || ""}
              onChange={(e) =>
                updateState({
                  ...state,
                  javaPath: e.target.value || null,
                })
              }
              placeholder="/usr/bin/java (leave empty for default)"
            />
          </div>

          <div className="flex items-center justify-between gap-4">
            <Label htmlFor="launch-behavior" className="shrink-0">
              <span>{t("settings.launchBehavior")}</span>
            </Label>
            <Select
              value={
                state.launchBehavior ??
                (state.closeAfterLaunch ? "hide" : "keep")
              }
              onValueChange={(val) => {
                if (!val) return;
                const behavior = val as "keep" | "hide" | "exit";
                updateState({
                  ...state,
                  launchBehavior: behavior,
                  closeAfterLaunch: behavior !== "keep",
                });
              }}
            >
              <SelectTrigger id="launch-behavior" className="w-[240px]">
                <SelectValue>
                  {(val: string | null) => {
                    const labels: Record<string, string> = {
                      keep: t("settings.launchBehaviorKeep"),
                      hide: t("settings.launchBehaviorHide"),
                      exit: t("settings.launchBehaviorExit"),
                    };
                    return (
                      labels[val ?? "keep"] ?? t("settings.launchBehaviorKeep")
                    );
                  }}
                </SelectValue>
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="keep">
                  {t("settings.launchBehaviorKeep")}
                </SelectItem>
                <SelectItem value="hide">
                  {t("settings.launchBehaviorHide")}
                </SelectItem>
                <SelectItem value="exit">
                  {t("settings.launchBehaviorExit")}
                </SelectItem>
              </SelectContent>
            </Select>
          </div>

          <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between gap-2">
              <Label htmlFor="download-speed-limit">
                {t("settings.downloadSpeedLimit")}
              </Label>
              <span className="text-muted-foreground text-xs">
                {(state.downloadSpeedLimitKbps ?? 0) === 0
                  ? t("settings.downloadSpeedUnlimited")
                  : `${state.downloadSpeedLimitKbps} KB/s`}
              </span>
            </div>
            <Input
              id="download-speed-limit"
              type="number"
              min={0}
              max={1000000}
              step={512}
              value={state.downloadSpeedLimitKbps ?? 0}
              onChange={(e) =>
                updateState({
                  ...state,
                  downloadSpeedLimitKbps: Math.max(
                    0,
                    Math.min(1000000, parseInt(e.target.value, 10) || 0),
                  ),
                })
              }
            />
            <p className="text-muted-foreground text-[11px]">
              {t("settings.downloadSpeedLimitHint")}
            </p>
          </div>
        </TabsContent>

        <TabsContent value="window" className="flex flex-col gap-4 py-4">
          <div className="grid grid-cols-2 gap-4">
            <div className="flex flex-col gap-2">
              <Label>{t("settings.width")}</Label>
              <Input
                type="number"
                value={state.screenWidth}
                onChange={(e) =>
                  updateState({
                    ...state,
                    screenWidth: parseInt(e.target.value) || 854,
                  })
                }
              />
            </div>
            <div className="flex flex-col gap-2">
              <Label>{t("settings.height")}</Label>
              <Input
                type="number"
                value={state.screenHeight}
                onChange={(e) =>
                  updateState({
                    ...state,
                    screenHeight: parseInt(e.target.value) || 480,
                  })
                }
              />
            </div>
          </div>

          <div className="flex items-center justify-between">
            <Label
              htmlFor="fullscreen"
              className="flex flex-col items-start gap-1"
            >
              <span>{t("settings.fullscreen")}</span>
            </Label>
            <Switch
              id="fullscreen"
              checked={state.fullscreen}
              onCheckedChange={(checked) =>
                updateState({ ...state, fullscreen: checked })
              }
            />
          </div>
        </TabsContent>

        <TabsContent value="versions" className="flex flex-col gap-4 py-4">
          <div className="flex items-center justify-between">
            <Label
              htmlFor="show-releases"
              className="flex flex-col items-start gap-1"
            >
              <span>{t("settings.showReleases")}</span>
            </Label>
            <Switch
              id="show-releases"
              checked={state.releaseFilter}
              onCheckedChange={(checked) => {
                updateState({ ...state, releaseFilter: checked });
                fetchVersions();
              }}
            />
          </div>
          <div className="flex items-center justify-between">
            <Label
              htmlFor="show-snapshots"
              className="flex flex-col items-start gap-1"
            >
              <span>{t("settings.showSnapshots")}</span>
            </Label>
            <Switch
              id="show-snapshots"
              checked={state.snapshotFilter}
              onCheckedChange={(checked) => {
                updateState({ ...state, snapshotFilter: checked });
                fetchVersions();
              }}
            />
          </div>
          <div className="flex items-center justify-between">
            <Label
              htmlFor="show-old"
              className="flex flex-col items-start gap-1"
            >
              <span>{t("settings.showOld")}</span>
            </Label>
            <Switch
              id="show-old"
              checked={state.legacyFilter}
              onCheckedChange={(checked) => {
                updateState({ ...state, legacyFilter: checked });
                fetchVersions();
              }}
            />
          </div>
        </TabsContent>
      </Tabs>

      <div className="border-border/40 text-muted-foreground flex items-center justify-between border-t pt-3 font-mono text-[11px]">
        <span>Obsy Launcher v{appVersion}</span>
        <div className="flex items-center gap-3">
          {totalPlaytime && (
            <span className="flex items-center gap-1 text-amber-400">
              <Clock className="h-3 w-3" />
              {t("playtime.title")}: {totalPlaytime}
            </span>
          )}
          {startupTimeMs !== null && (
            <span className="flex items-center gap-1 text-emerald-400">
              <Zap className="h-3 w-3" />
              {t("settings.startupTime", { ms: startupTimeMs })}
            </span>
          )}
          {appMemoryMb !== null && (
            <span className="flex items-center gap-1 text-sky-400">
              <Cpu className="h-3 w-3" />
              RAM: {appMemoryMb} MB
            </span>
          )}
        </div>
      </div>
    </DialogContent>
  );
};
