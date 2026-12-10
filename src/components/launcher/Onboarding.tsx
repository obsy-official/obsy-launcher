import { Button } from "@/components/ui/button";
import { useLauncherStore, type Language } from "@/state";
import {
  CheckCircle2,
  ChevronRight,
  Gamepad2,
  Globe,
  UserCircle2,
} from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { playStartupSound } from "@/lib/audio";
import { ProfileSelector } from "./ProfileSelector";

interface OnboardingProps {
  onComplete: () => void;
}

export const Onboarding = ({ onComplete }: OnboardingProps) => {
  const { t } = useTranslation();
  const [step, setStep] = useState(0);
  const language = useLauncherStore((s) => s.state?.language);
  const hasProfiles = useLauncherStore((s) => s.profiles.length > 0);

  useEffect(() => {
    playStartupSound();
  }, []);

  const handleLanguageChange = (lang: Language) => {
    const { state, updateState } = useLauncherStore.getState();
    if (state) {
      updateState({ ...state, language: lang });
    }
  };

  const handleNext = () => setStep((s) => s + 1);

  return (
    <div className="bg-background fixed inset-0 z-50 flex items-center justify-center p-4">
      {step === 0 && (
        <div
          key="step0"
          className="border-border/50 bg-card animate-in fade-in zoom-in-95 flex w-full max-w-md flex-col items-center justify-center gap-6 rounded-2xl border p-10 text-center shadow-2xl duration-200"
        >
          <div className="bg-primary/10 text-primary flex h-24 w-24 items-center justify-center rounded-full shadow-inner">
            <Gamepad2 className="h-12 w-12" />
          </div>
          <div>
            <h1 className="mb-2 text-3xl font-bold">
              {t("onboarding.welcome")}
            </h1>
            <p className="text-muted-foreground text-sm leading-relaxed">
              {t("onboarding.description")}
            </p>
          </div>

          {/* Language Selection Card */}
          <div className="border-border/50 bg-background/50 flex w-full flex-col gap-2.5 rounded-xl border p-3.5 shadow-sm">
            <div className="text-muted-foreground flex items-center justify-center gap-1.5 text-xs font-medium">
              <Globe className="text-primary h-3.5 w-3.5" />
              <span>
                {language === "RUSSIAN"
                  ? "Выберите язык / Select language"
                  : "Select language / Выберите язык"}
              </span>
            </div>
            <div className="grid grid-cols-2 gap-2">
              <Button
                type="button"
                variant={language === "RUSSIAN" ? "default" : "outline"}
                className="h-9 cursor-pointer gap-2 text-xs font-medium transition-colors"
                onClick={() => handleLanguageChange("RUSSIAN")}
              >
                <span className="text-sm">🇷🇺</span>
                <span>Русский</span>
              </Button>
              <Button
                type="button"
                variant={language === "ENGLISH" ? "default" : "outline"}
                className="h-9 cursor-pointer gap-2 text-xs font-medium transition-colors"
                onClick={() => handleLanguageChange("ENGLISH")}
              >
                <span className="text-sm">🇬🇧</span>
                <span>English</span>
              </Button>
            </div>
          </div>

          <Button
            className="mt-2 h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-xl text-sm font-semibold shadow-sm transition-transform active:scale-[0.98]"
            onClick={handleNext}
          >
            <span>{t("onboarding.getStarted")}</span>
            <ChevronRight className="h-4 w-4 shrink-0" />
          </Button>
        </div>
      )}

      {step === 1 && (
        <div
          key="step1"
          className="border-border/50 bg-card animate-in fade-in zoom-in-95 flex w-full max-w-md flex-col items-center justify-center gap-6 rounded-2xl border p-10 shadow-2xl duration-200"
        >
          <div className="bg-primary/10 text-primary flex h-16 w-16 items-center justify-center rounded-full shadow-inner">
            <UserCircle2 className="h-8 w-8" />
          </div>
          <div className="text-center">
            <h2 className="mb-2 text-2xl font-bold">
              {t("onboarding.profilesTitle")}
            </h2>
            <p className="text-muted-foreground text-sm">
              {t("onboarding.profilesDesc")}
            </p>
          </div>
          <div className="border-border/50 bg-background w-full rounded-xl border p-4 shadow-inner">
            <ProfileSelector />
          </div>
          <Button
            className="mt-4 h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-xl text-sm font-semibold shadow-sm transition-transform active:scale-[0.98]"
            variant={hasProfiles ? "default" : "secondary"}
            onClick={handleNext}
          >
            <span>{t("onboarding.continue")}</span>
            <ChevronRight className="h-4 w-4 shrink-0" />
          </Button>
        </div>
      )}

      {step === 2 && (
        <div
          key="step2"
          className="border-border/50 bg-card animate-in fade-in zoom-in-95 flex w-full max-w-md flex-col items-center justify-center gap-6 rounded-2xl border p-10 text-center shadow-2xl duration-200"
        >
          <div className="bg-primary/10 text-primary flex h-24 w-24 items-center justify-center rounded-full shadow-inner">
            <CheckCircle2 className="h-12 w-12" />
          </div>
          <div>
            <h2 className="mb-2 text-3xl font-bold">
              {t("onboarding.readyTitle")}
            </h2>
            <p className="text-muted-foreground">{t("onboarding.readyDesc")}</p>
          </div>
          <Button
            className="mt-4 h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-xl text-sm font-semibold shadow-sm transition-transform active:scale-[0.98]"
            onClick={onComplete}
          >
            <span>{t("onboarding.finish")}</span>
          </Button>
        </div>
      )}
    </div>
  );
};
