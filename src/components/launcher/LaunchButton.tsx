import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Loader2, Play, RotateCw } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { parseLauncherError, type ParsedLauncherError } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { addonRegistry } from "@/lib/addons/registry";
import { useLauncherStore, type GameInstance } from "@/state";

interface LaunchProgress {
  status: string;
  progress: number;
  detail?: string;
}

type LaunchSession = {
  instance: GameInstance;
  progress: LaunchProgress;
};

export function useInstanceLaunch() {
  const state = useLauncherStore((store) => store.state);
  const [session, setSession] = useState<LaunchSession | null>(null);
  const [isRunning, setIsRunning] = useState(false);
  const [failure, setFailure] = useState<ParsedLauncherError | null>(null);
  const [lastFailedInstance, setLastFailedInstance] =
    useState<GameInstance | null>(null);
  const pendingRef = useRef(false);

  useEffect(() => {
    let active = true;
    const subscription = listen<LaunchProgress>(
      "launch-progress",
      ({ payload }) => {
        if (payload.status === "finished") {
          pendingRef.current = false;
          setSession(null);
          setIsRunning(false);
          return;
        }

        if (payload.status === "success") setIsRunning(true);
        setSession(
          (current) =>
            current && { instance: current.instance, progress: payload },
        );
      },
    );
    invoke<boolean>("is_game_running")
      .then((running) => {
        if (active && running) setIsRunning(true);
      })
      .catch(console.error);

    return () => {
      active = false;
      subscription.then((unlisten) => unlisten()).catch(console.error);
    };
  }, []);

  const launch = async (instance: GameInstance) => {
    const profileId = state?.selectedProfileId;
    if (!profileId || pendingRef.current || isRunning) return;

    pendingRef.current = true;
    setSession({ instance, progress: { status: "starting", progress: 0 } });
    setFailure(null);
    setLastFailedInstance(null);
    const context = {
      profileId,
      versionId: instance.id,
      jvmArguments: state.jvmArguments.split(/\s+/).filter(Boolean),
      environment: {},
    };
    try {
      await useLauncherStore.getState().selectVersion(instance.id);
      if (!(await addonRegistry.runBeforeLaunchHooks(context))) {
        pendingRef.current = false;
        setSession(null);
        setFailure({ message: "launch.blockedByAddon", retryable: false });
        return;
      }
      addonRegistry.emit("game:launching", {
        profileId,
        versionId: instance.id,
      });
      await invoke("launch_game", { profileId, versionId: instance.id });
      void useLauncherStore.getState().fetchVersions();
    } catch (error) {
      pendingRef.current = false;
      setSession(null);
      setFailure(parseLauncherError(error));
      setLastFailedInstance(instance);
    }
  };

  return {
    session,
    isRunning,
    failure,
    lastFailedInstance,
    busy: session !== null || isRunning,
    canPlay: Boolean(state?.selectedProfileId),
    launch,
  };
}

type InstanceLaunch = ReturnType<typeof useInstanceLaunch>;

export function LaunchButton({
  launch,
  instance,
  className,
}: {
  launch: InstanceLaunch;
  instance: GameInstance;
  className?: string;
}) {
  const { t } = useTranslation();
  const current = launch.session?.instance.id === instance.id;
  const label = current
    ? t(launch.isRunning ? "launch.running" : "launch.starting")
    : t("launch.play");
  return (
    <Button
      size="lg"
      className={cn("h-auto min-h-11 text-base whitespace-normal", className)}
      type="button"
      disabled={!launch.canPlay || launch.busy}
      onClick={() => void launch.launch(instance)}
      aria-label={t("instances.playNamed", {
        name: instance.name,
        action: label,
      })}
    >
      {current && !launch.isRunning ? (
        <Loader2 className="animate-spin" />
      ) : (
        <Play aria-hidden="true" />
      )}
      {label}
    </Button>
  );
}

export function LaunchFeedback({ launch }: { launch: InstanceLaunch }) {
  const { t } = useTranslation();
  if (launch.failure) {
    const detail =
      launch.failure.code === "DISK_SPACE" &&
      launch.failure.requiredMb !== undefined &&
      launch.failure.availableMb !== undefined
        ? t("launch.diskSpaceError", {
            requiredMb: launch.failure.requiredMb,
            availableMb: launch.failure.availableMb,
          })
        : t(launch.failure.message, {
            defaultValue: launch.failure.message,
          });
    return (
      <div
        role="alert"
        className="border-destructive/30 bg-destructive/10 flex flex-wrap items-center justify-between gap-3 rounded-xl border px-4 py-3 text-sm break-words"
      >
        <p className="min-w-0 flex-1">
          {t("instances.launchError", { detail })}
        </p>
        {launch.failure.retryable &&
          launch.lastFailedInstance &&
          !launch.busy && (
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => void launch.launch(launch.lastFailedInstance!)}
            >
              <RotateCw aria-hidden="true" className="size-3.5" />
              {t("launch.retry")}
            </Button>
          )}
      </div>
    );
  }
  if (!launch.session) return null;

  const { instance, progress } = launch.session;
  return (
    <div className="bg-muted/40 space-y-2 rounded-xl border px-4 py-3">
      <p className="flex flex-wrap items-center justify-between gap-2 text-sm">
        <span className="font-medium">{instance.name}</span>
        <span className="text-muted-foreground">
          {t(
            launch.isRunning ? "launch.running" : `launch.${progress.status}`,
            {
              defaultValue: progress.status,
            },
          )}
          {progress.detail && ` · ${progress.detail}`}
        </span>
      </p>
      {!launch.isRunning && (
        <Progress
          aria-label={t("launch.starting")}
          value={Math.round(progress.progress * 100)}
        />
      )}
    </div>
  );
}
