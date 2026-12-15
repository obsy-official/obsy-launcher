import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";
import { lazy, Suspense, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { Header } from "./components/launcher/Header";
import { addGameLog } from "./lib/logger";
import { InstanceLibrary } from "./components/launcher/InstanceLibrary";
import "./i18n";
import { useLauncherStore } from "./state";
import { useAddonStore } from "./lib/addons/addonStore";

const Onboarding = lazy(() =>
  import("./components/launcher/Onboarding").then((mod) => ({
    default: mod.Onboarding,
  })),
);

const App = () => {
  const hasState = useLauncherStore((s) => s.state !== null);
  const language = useLauncherStore((s) => s.state?.language);
  const selectedProfileId = useLauncherStore((s) => s.state?.selectedProfileId);
  const { t, i18n } = useTranslation();
  const [addonSearch, setAddonSearch] = useState<string | null>(null);
  const [updateStatus, setUpdateStatus] = useState<string | null>(null);
  const [showOnboarding, setShowOnboarding] = useState(() => {
    return localStorage.getItem("hasCompletedOnboarding") !== "true";
  });

  useEffect(() => {
    let isMounted = true;

    const checkForAppUpdates = async () => {
      try {
        const update = await check();
        if (update && isMounted) {
          setUpdateStatus(
            t("updater.downloading", { version: update.version }),
          );
          let downloaded = 0;
          let contentLength = 0;
          await update.downloadAndInstall((event) => {
            if (!isMounted) return;
            switch (event.event) {
              case "Started":
                contentLength = event.data.contentLength || 0;
                break;
              case "Progress":
                downloaded += event.data.chunkLength;
                if (contentLength > 0) {
                  setUpdateStatus(
                    t("updater.downloadingProgress", {
                      version: update.version,
                      progress: Math.round((downloaded / contentLength) * 100),
                    }),
                  );
                }
                break;
              case "Finished":
                setUpdateStatus(t("updater.restarting"));
                break;
            }
          });

          if (isMounted) {
            await relaunch();
          }
        }
      } catch (error) {
        console.error("Failed to check for updates", error);
        if (isMounted) {
          setUpdateStatus(null);
        }
      }
    };

    const { bootstrap, fetchVersions } = useLauncherStore.getState();

    if (!import.meta.env.DEV) void checkForAppUpdates();
    useAddonStore.getState().initAddons();
    bootstrap().then(() => {
      const ms = useLauncherStore.getState().startupTimeMs;
      if (ms) {
        addGameLog("info", `[Obsy] Launcher initialized in ${ms} ms`);
      }
    });
    fetchVersions();

    return () => {
      isMounted = false;
    };
  }, [t]);

  useEffect(() => {
    const unlistenLog = listen<string>("minecraft-log", (event) => {
      addGameLog("info", `[Minecraft] ${event.payload}`);
    });
    const unlistenErr = listen<string>("minecraft-error", (event) => {
      addGameLog("error", `[Minecraft] ${event.payload}`);
    });

    return () => {
      unlistenLog.then((f) => f());
      unlistenErr.then((f) => f());
    };
  }, []);

  useEffect(() => {
    const applyHiddenState = (hidden: boolean) => {
      document.documentElement.classList.toggle("obsy-paused", hidden);
      (window as unknown as { __obsyHidden?: boolean }).__obsyHidden = hidden;
      window.dispatchEvent(
        new CustomEvent("obsy:visibility", { detail: { hidden } }),
      );
    };

    const handleVisibilityChange = () => {
      applyHiddenState(document.hidden);
    };

    const unlistenVisibility = listen<boolean>(
      "launcher-visibility",
      (event) => {
        applyHiddenState(!event.payload);
      },
    );

    document.addEventListener("visibilitychange", handleVisibilityChange);
    return () => {
      document.removeEventListener("visibilitychange", handleVisibilityChange);
      unlistenVisibility.then((f) => f());
      applyHiddenState(false);
    };
  }, []);

  useEffect(() => {
    if (language) {
      const nextLang = language === "RUSSIAN" ? "ru" : "en";
      localStorage.setItem("obsy:lang", nextLang);
      if (i18n.language !== nextLang) {
        i18n.changeLanguage(nextLang);
      }
    }
  }, [language, i18n]);

  useEffect(() => {
    if (selectedProfileId) {
      const { refreshProfileToken, refreshProfileSkin } =
        useLauncherStore.getState();
      refreshProfileToken(selectedProfileId);
      refreshProfileSkin(selectedProfileId);
    }
  }, [selectedProfileId]);

  return (
    <div className="bg-background text-foreground flex h-screen w-screen flex-col overflow-hidden font-sans">
      {showOnboarding && (
        <Suspense fallback={null}>
          <Onboarding
            onComplete={() => {
              localStorage.setItem("hasCompletedOnboarding", "true");
              setShowOnboarding(false);
            }}
          />
        </Suspense>
      )}
      <Header addonSearch={addonSearch} onAddonSearchChange={setAddonSearch} />
      <main className="flex min-h-0 flex-1 flex-col overflow-y-auto min-[900px]:overflow-hidden">
        {updateStatus && (
          <p
            role="status"
            className="text-primary px-6 pt-3 text-center text-sm"
          >
            {updateStatus}
          </p>
        )}
        {hasState && (
          <InstanceLibrary
            onOpenModrinthAddon={() => setAddonSearch("Modrinth")}
          />
        )}
      </main>
    </div>
  );
};

export default App;
