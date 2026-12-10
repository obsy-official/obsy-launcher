import { memo } from "react";
import { Box, Cog, Flame, Layers3, Mountain, Settings } from "lucide-react";
import { useTranslation } from "react-i18next";
import crystals from "@/assets/instance-covers/crystals.webp";
import meadow from "@/assets/instance-covers/meadow.webp";
import mountains from "@/assets/instance-covers/mountains.webp";
import railway from "@/assets/instance-covers/railway.webp";
import type { GameInstance } from "@/state";
import { DeleteInstanceButton } from "./InstanceControls";
import { LaunchButton, type useInstanceLaunch } from "./LaunchButton";

const defaultCover = { cover: meadow, icon: Box };
const coverByLoader = new Map([
  ["fabric", { cover: mountains, icon: Mountain }],
  ["forge", { cover: railway, icon: Cog }],
  ["neoforge", { cover: crystals, icon: Flame }],
  ["quilt", { cover: crystals, icon: Layers3 }],
]);

const unitFormatters = new Map<
  string,
  {
    second: Intl.NumberFormat;
    minute: Intl.NumberFormat;
    hour: Intl.NumberFormat;
    date: Intl.DateTimeFormat;
  }
>();

function getFormatters(language: string) {
  let cached = unitFormatters.get(language);
  if (!cached) {
    cached = {
      second: new Intl.NumberFormat(language, {
        style: "unit",
        unit: "second",
        unitDisplay: "short",
      }),
      minute: new Intl.NumberFormat(language, {
        style: "unit",
        unit: "minute",
        unitDisplay: "short",
      }),
      hour: new Intl.NumberFormat(language, {
        style: "unit",
        unit: "hour",
        unitDisplay: "short",
      }),
      date: new Intl.DateTimeFormat(language, { dateStyle: "medium" }),
    };
    unitFormatters.set(language, cached);
  }
  return cached;
}

function formatPlaytime(seconds: number, language: string) {
  const fmt = getFormatters(language);
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (!hours && !minutes) {
    return fmt.second.format(seconds);
  }

  return [
    hours && fmt.hour.format(hours),
    minutes && fmt.minute.format(minutes),
  ]
    .filter(Boolean)
    .join(" ");
}

export const InstanceCard = memo(function InstanceCard({
  instance,
  versionLabel,
  launch,
  onOpen,
  onDeleted,
}: {
  instance: GameInstance;
  versionLabel: string;
  launch: ReturnType<typeof useInstanceLaunch>;
  onOpen: () => void;
  onDeleted: () => void;
}) {
  const { t, i18n } = useTranslation();
  const { cover, icon: Icon } =
    coverByLoader.get(instance.loader ?? "") ?? defaultCover;

  return (
    <article className="group/card hover:border-primary/30 relative flex h-full flex-col overflow-hidden rounded-xl border bg-neutral-900/80 transition-colors">
      <div
        aria-hidden="true"
        className="relative h-[72px] shrink-0 bg-neutral-800"
      >
        <img
          src={cover}
          alt=""
          decoding="async"
          className="size-full object-cover"
        />

        <span className="absolute -bottom-2 left-3 grid size-9 place-items-center rounded-lg border border-white/15 bg-neutral-950 text-neutral-100">
          <Icon className="size-[18px]" strokeWidth={1.5} />
        </span>
      </div>
      <div className="min-w-0 space-y-0.5 px-3 pt-4 pb-3">
        <h3 className="truncate text-sm font-semibold" title={instance.name}>
          {instance.name}
        </h3>
        <p className="text-muted-foreground truncate text-xs">{versionLabel}</p>
        {instance.playtimeSeconds > 0 ? (
          <p className="text-muted-foreground truncate text-xs tabular-nums">
            {t("instances.playtime", {
              duration: formatPlaytime(instance.playtimeSeconds, i18n.language),
            })}
          </p>
        ) : instance.lastPlayed ? (
          <p className="text-muted-foreground truncate text-xs tabular-nums">
            {t("instances.lastPlayed", {
              date: getFormatters(i18n.language).date.format(
                instance.lastPlayed * 1000,
              ),
            })}
          </p>
        ) : null}
      </div>
      <button
        type="button"
        onClick={onOpen}
        aria-label={t("instances.openNamed", { name: instance.name })}
        className="group/open focus-visible:ring-primary/65 absolute inset-0 z-10 cursor-pointer rounded-[inherit] outline-none focus-visible:ring-2 focus-visible:ring-inset"
      >
        <span
          title={t("instances.manage")}
          className="absolute top-2 right-12 grid size-8 place-items-center rounded-full border border-white/15 bg-neutral-950/85 text-white transition-colors group-hover/open:bg-neutral-700"
        >
          <Settings aria-hidden="true" className="size-4" strokeWidth={1.5} />
        </span>
      </button>
      <LaunchButton
        instance={instance}
        launch={launch}
        className="relative z-20 mx-3 mt-auto mb-3 disabled:pointer-events-auto"
      />
      <DeleteInstanceButton
        instance={instance}
        busy={launch.busy}
        onDeleted={onDeleted}
        className="absolute top-2 right-2 z-20 size-8 rounded-full border border-white/15 bg-red-950 text-red-100 hover:bg-red-800 hover:text-red-50 disabled:pointer-events-auto disabled:bg-neutral-900 disabled:text-neutral-500 disabled:opacity-100 aria-expanded:bg-red-800"
      />
    </article>
  );
});
