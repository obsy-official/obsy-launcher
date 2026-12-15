import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowLeft, Blocks, Box } from "lucide-react";
import { useTranslation } from "react-i18next";
import { PluginSlot } from "@/components/addons/PluginSlot";
import { Button } from "@/components/ui/button";
import { useLauncherStore, type GameInstance } from "@/state";
import { useAddonSlots } from "@/lib/addons/registry";
import { CreateInstanceModal } from "./CreateInstanceModal";
import { InstanceControls } from "./InstanceControls";
import { InstanceCard } from "./InstanceCard";
import { InstanceMods } from "./InstanceMods";
import {
  LaunchButton,
  LaunchFeedback,
  useInstanceLaunch,
} from "./LaunchButton";
import { ProfileSelector } from "./ProfileSelector";

const FALLBACK_VERSIONS = [
  "1.21.4",
  "1.21.1",
  "1.20.4",
  "1.20.1",
  "1.19.2",
  "1.16.5",
  "1.12.2",
];

const MOD_LOADERS: Record<string, string> = {
  fabric: "Fabric",
  forge: "Forge",
  neoforge: "NeoForge",
  quilt: "Quilt",
};

const collatorCache = new Map<string, Intl.Collator>();
function getVersionCollator(language: string) {
  let collator = collatorCache.get(language);
  if (!collator) {
    collator = new Intl.Collator(language, { numeric: true });
    collatorCache.set(language, collator);
  }
  return collator;
}

function versionLabel(instance: GameInstance, includeLoaderVersion = false) {
  const loader = instance.loader;
  const name = loader ? MOD_LOADERS[loader] || loader : "Vanilla";
  const version = instance.loaderVersion;
  return `${instance.minecraftVersion} · ${name}${includeLoaderVersion && version && version !== "latest" ? ` ${version}` : ""}`;
}

export function InstanceLibrary({
  onOpenModrinthAddon,
}: {
  onOpenModrinthAddon: () => void;
}) {
  const { t, i18n } = useTranslation();

  const versions = useLauncherStore((store) => store.versions);
  const hasSelectedProfile = useLauncherStore((store) =>
    store.profiles.some(
      (profile) => profile.id === store.state?.selectedProfileId,
    ),
  );
  const sideSlots = useAddonSlots("dashboard.side");
  const hasSidebar = sideSlots.some(
    ({ addonId }) => addonId !== "skin-3d-viewer" || hasSelectedProfile,
  );
  const instances = useLauncherStore((store) => store.instances);
  const [openedId, setOpenedId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const focusHeading = useRef(false);
  const heading = useRef<HTMLHeadingElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const launch = useInstanceLaunch();

  const refresh = useCallback(async () => {
    try {
      const library = await invoke<GameInstance[]>("list_instances");
      useLauncherStore.getState().setInstances(library);
      setError(null);
    } catch (error) {
      setError(String(error));
    }
  }, []);

  const prevRunningRef = useRef(launch.isRunning);

  useEffect(() => {
    if (useLauncherStore.getState().instances === null) {
      void refresh();
    }
  }, [refresh]);

  useEffect(() => {
    const wasRunning = prevRunningRef.current;
    prevRunningRef.current = launch.isRunning;
    if (wasRunning && !launch.isRunning) {
      void refresh();
    }
  }, [launch.isRunning, refresh]);

  const instance = instances?.find(({ id }) => id === openedId);
  useEffect(() => {
    if (focusHeading.current && (instance || openedId === null)) {
      content.current?.scrollTo({ top: 0, behavior: "instant" });
      heading.current?.focus();
      focusHeading.current = false;
    }
  }, [instance, openedId]);

  function navigate(id: string | null) {
    focusHeading.current = true;
    setOpenedId(id);
    setError(null);
  }

  const availableMcVersions = useMemo(
    () =>
      versions
        .filter(({ type }) =>
          ["release", "snapshot", "old_beta", "old_alpha"].includes(type),
        )
        .map(({ id }) => id),
    [versions],
  );

  const { groups, groupedVersions } = useMemo(() => {
    const nextGroups = new Map<string, GameInstance[]>();
    for (const item of instances ?? []) {
      const group = nextGroups.get(item.minecraftVersion);
      if (group) group.push(item);
      else nextGroups.set(item.minecraftVersion, [item]);
    }
    const versionsByNewest = getVersionCollator(i18n.language);
    const nextGroupedVersions = [...nextGroups.keys()].sort((a, b) =>
      versionsByNewest.compare(b, a),
    );
    return { groups: nextGroups, groupedVersions: nextGroupedVersions };
  }, [instances, i18n.language]);

  return (
    <div className="instance-library mx-auto w-full max-w-7xl shrink-0 items-start gap-x-3 gap-y-4 px-6 py-6 min-[900px]:min-h-0 min-[900px]:flex-1 lg:px-8">
      <div className="min-w-0 space-y-4 [grid-area:heading]">
        {instance ? (
          <>
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={() => navigate(null)}
            >
              <ArrowLeft aria-hidden="true" />
              {t("instances.title")}
            </Button>
            <div className="from-primary/10 to-muted/20 flex flex-wrap items-center justify-between gap-5 rounded-2xl border bg-linear-to-br p-5 sm:p-6">
              <div className="flex min-w-0 items-center gap-4">
                <div className="bg-background/70 text-primary grid size-14 shrink-0 place-items-center rounded-xl border">
                  <Box aria-hidden="true" className="size-7" />
                </div>
                <div className="min-w-0">
                  <h1
                    ref={heading}
                    tabIndex={-1}
                    className="text-2xl font-semibold wrap-break-word"
                  >
                    {instance.name}
                  </h1>
                  <p className="text-muted-foreground mt-1 text-sm">
                    {versionLabel(instance, true)}
                  </p>
                </div>
              </div>
              <div className="flex items-center gap-2">
                <InstanceControls
                  key={instance.id}
                  instance={instance}
                  busy={launch.busy}
                  onDeleted={() => {
                    navigate(null);
                    void refresh();
                  }}
                />
                <LaunchButton instance={instance} launch={launch} />
              </div>
            </div>
          </>
        ) : (
          <div className="flex flex-wrap items-center justify-between gap-4">
            <h1
              ref={heading}
              tabIndex={-1}
              className="text-2xl font-semibold tracking-tight"
            >
              {t("instances.title")}
            </h1>
            <CreateInstanceModal
              availableMcVersions={
                availableMcVersions.length
                  ? availableMcVersions
                  : FALLBACK_VERSIONS
              }
              onCreated={async (id) => {
                await refresh();
                navigate(id);
              }}
            />
          </div>
        )}
      </div>
      <aside className="min-w-0 space-y-3 [grid-area:profile] min-[900px]:max-h-full min-[900px]:overflow-y-auto">
        {hasSidebar && (
          <PluginSlot
            name="dashboard.side"
            className="hidden min-[900px]:flex"
          />
        )}
        <div
          className={
            hasSidebar ? "w-72 max-w-full min-[900px]:w-64" : "w-72 max-w-full"
          }
        >
          <ProfileSelector />
        </div>
      </aside>
      <div
        ref={content}
        className="instance-library-content min-w-0 space-y-4 [grid-area:content]"
      >
        <PluginSlot name="dashboard.widgets" />
        <LaunchFeedback launch={launch} />
        {error && (
          <p role="alert" className="text-sm break-words">
            {t("instances.libraryError", { detail: error })}
          </p>
        )}
        {instance ? (
          <InstanceMods
            key={instance.id}
            instance={instance}
            busy={launch.busy}
            onOpenModrinthAddon={onOpenModrinthAddon}
          />
        ) : instances === null ? (
          !error && (
            <p className="text-muted-foreground text-sm">
              {t("instances.loading")}
            </p>
          )
        ) : instances.length === 0 ? (
          <div className="bg-muted/15 flex flex-col items-center gap-2 rounded-2xl border border-dashed px-6 py-16 text-center">
            <Blocks
              aria-hidden="true"
              className="text-muted-foreground mb-2 size-8"
            />
            <p className="font-medium">{t("instances.empty")}</p>
            <p className="text-muted-foreground text-sm">
              {t("instances.emptyHint")}
            </p>
          </div>
        ) : (
          <div className="space-y-4">
            {groupedVersions.map((minecraftVersion) => (
              <section key={minecraftVersion} aria-label={minecraftVersion}>
                <h2 className="mb-2 text-base font-semibold tabular-nums">
                  {minecraftVersion}
                </h2>
                <ul className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,11rem),1fr))] gap-3">
                  {groups.get(minecraftVersion)?.map((item) => (
                    <li
                      key={item.id}
                      className="[contain-intrinsic-size:220px] [content-visibility:auto]"
                    >
                      <InstanceCard
                        instance={item}
                        versionLabel={versionLabel(item)}
                        launch={launch}
                        onOpen={() => navigate(item.id)}
                        onDeleted={() => void refresh()}
                      />
                    </li>
                  ))}
                </ul>
              </section>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
