import { Button } from "@/components/ui/button";
import {
  Command,
  CommandGroup,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { useMsaAuth } from "@/lib/useMsaAuth";
import { useLauncherStore } from "@/state";
import { invoke } from "@tauri-apps/api/core";
import {
  ChevronsUpDown,
  ExternalLink,
  Loader2,
  Plus,
  Trash2,
  UserX,
} from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ProfileAvatar } from "./ProfileAvatar";

export const ProfileSelector = () => {
  const hasState = useLauncherStore((s) => s.state !== null);
  const selectedProfileId = useLauncherStore(
    (s) => s.state?.selectedProfileId ?? null,
  );
  const profiles = useLauncherStore((s) => s.profiles);
  const { t } = useTranslation();

  const [open, setOpen] = useState(false);
  const [newUsername, setNewUsername] = useState("");
  const [isDialogOpen, setIsDialogOpen] = useState(false);

  const {
    msaData,
    isPolling: isMsaPolling,
    error: msaError,
    startAuth: handleMsaAuth,
    reset: resetMsaAuth,
  } = useMsaAuth(() => {
    setIsDialogOpen(false);
  });

  if (!hasState) return null;

  const handleAddProfile = () => {
    const trimmed = newUsername.trim();
    if (trimmed) {
      useLauncherStore.getState().addOfflineProfile(trimmed);
      setNewUsername("");
      setIsDialogOpen(false);
    }
  };

  const selectedProfile = profiles.find((p) => p.id === selectedProfileId);

  return (
    <div className="flex w-full flex-col gap-2">
      <Label>{t("profile.selectProfile")}</Label>
      <div className="flex w-full items-center gap-2">
        <Popover open={open} onOpenChange={setOpen}>
          <PopoverTrigger
            render={
              <Button
                variant="outline"
                role="combobox"
                aria-expanded={open}
                className="hover:border-primary/50 focus:ring-primary/20 w-full min-w-0 flex-1 justify-between font-normal transition-colors duration-300"
              />
            }
          >
            {selectedProfile ? (
              <div className="flex min-w-0 flex-1 items-center gap-2 overflow-hidden pl-0.5 text-left">
                <ProfileAvatar username={selectedProfile.username} />
                <span className="flex min-w-0 items-baseline gap-1">
                  <span className="truncate font-medium">
                    {selectedProfile.username}
                  </span>
                  <span className="text-muted-foreground shrink-0 text-xs font-normal">
                    (
                    {selectedProfile.microsoft
                      ? t("profile.microsoft")
                      : t("profile.offline")}
                    )
                  </span>
                </span>
              </div>
            ) : (
              <span className="text-muted-foreground truncate">
                {t("profile.selectAccount")}
              </span>
            )}
            <ChevronsUpDown className="h-4 w-4 shrink-0 opacity-50" />
          </PopoverTrigger>
          <PopoverContent>
            {profiles.length === 0 ? (
              <div className="flex flex-col items-center justify-center gap-2.5 px-3 py-6 text-center">
                <div className="bg-muted/60 text-muted-foreground flex h-10 w-10 items-center justify-center rounded-full">
                  <UserX className="h-5 w-5" />
                </div>
                <div className="flex flex-col gap-0.5">
                  <p className="text-foreground text-sm font-medium">
                    {t("profile.noProfiles")}
                  </p>
                </div>
                <Button
                  size="sm"
                  variant="outline"
                  className="hover:border-primary/50 hover:bg-primary/10 hover:text-primary mt-1 gap-1.5 text-xs transition-colors"
                  onClick={() => {
                    setOpen(false);
                    setIsDialogOpen(true);
                  }}
                >
                  <Plus className="h-3.5 w-3.5" />
                  <span>{t("profile.addProfileTitle")}</span>
                </Button>
              </div>
            ) : (
              <Command>
                <CommandList>
                  <CommandGroup>
                    {profiles.map((p) => (
                      <CommandItem
                        key={p.id}
                        value={p.id}
                        onSelect={() => {
                          useLauncherStore.getState().selectProfile(p.id);
                          setOpen(false);
                        }}
                        data-checked={selectedProfileId === p.id}
                      >
                        <div className="flex w-full items-center justify-between pr-1">
                          <div className="flex min-w-0 items-center gap-2.5">
                            <ProfileAvatar username={p.username} />
                            <span className="truncate font-medium">
                              {p.username}
                            </span>
                          </div>
                          <span className="text-muted-foreground ml-2 shrink-0 text-xs">
                            {p.microsoft
                              ? t("profile.microsoft")
                              : t("profile.offline")}
                          </span>
                        </div>
                      </CommandItem>
                    ))}
                  </CommandGroup>
                </CommandList>
              </Command>
            )}
          </PopoverContent>
        </Popover>

        <div className="flex gap-2">
          <Dialog
            open={isDialogOpen}
            onOpenChange={(open) => {
              setIsDialogOpen(open);
              if (!open) {
                resetMsaAuth();
              }
            }}
          >
            <DialogTrigger
              render={
                <Button
                  variant="outline"
                  size="icon"
                  className="hover:bg-primary/10 hover:text-primary transition-all hover:scale-105 active:scale-95"
                />
              }
            >
              <Plus className="h-4 w-4" />
            </DialogTrigger>
            <DialogContent className="sm:max-w-md">
              <DialogHeader>
                <DialogTitle>{t("profile.addProfileTitle")}</DialogTitle>
              </DialogHeader>
              <Tabs defaultValue="offline" className="w-full">
                <TabsList className="grid w-full grid-cols-2">
                  <TabsTrigger value="offline" className="transition-colors">
                    {t("profile.offline")}
                  </TabsTrigger>
                  <TabsTrigger value="microsoft" className="transition-colors">
                    {t("profile.microsoft")}
                  </TabsTrigger>
                </TabsList>

                <div className="relative overflow-hidden">
                  <TabsContent
                    value="offline"
                    className="mt-0 flex flex-col gap-4 py-4"
                  >
                    <div className="animate-in fade-in flex flex-col gap-4 duration-150">
                      <div className="flex flex-col gap-2">
                        <Label htmlFor="username">
                          {t("profile.username")}
                        </Label>
                        <Input
                          id="username"
                          placeholder={t("profile.enterNickname")}
                          value={newUsername}
                          onChange={(e) => setNewUsername(e.target.value)}
                          onKeyDown={(e) =>
                            e.key === "Enter" && handleAddProfile()
                          }
                          className="hover:border-primary/50 focus-visible:ring-primary/20 transition-colors"
                        />
                      </div>
                      <Button
                        onClick={handleAddProfile}
                        disabled={!newUsername.trim()}
                        className="mt-2 transition-colors"
                      >
                        {t("profile.addOfflineProfile")}
                      </Button>
                    </div>
                  </TabsContent>

                  <TabsContent
                    value="microsoft"
                    className="mt-0 flex flex-col gap-4 py-4"
                  >
                    <div className="animate-in fade-in flex flex-col gap-4 duration-150">
                      {!msaData && !isMsaPolling && (
                        <Button
                          onClick={handleMsaAuth}
                          className="w-full transition-colors"
                        >
                          {t("profile.addMicrosoftProfile")}
                        </Button>
                      )}
                      {msaData && (
                        <div className="animate-in fade-in zoom-in-95 flex flex-col items-center justify-center gap-4 py-4 text-center duration-150">
                          <p className="text-muted-foreground text-sm">
                            {t("profile.microsoftLoginInstructions")}
                          </p>
                          <div className="bg-muted rounded-lg px-4 py-2 text-3xl font-bold tracking-widest shadow-inner select-all">
                            {msaData.user_code}
                          </div>
                          <Button
                            variant="outline"
                            className="hover:bg-accent mt-2 w-full transition-colors"
                            onClick={() =>
                              invoke("open_external_url", {
                                url: msaData.verification_uri,
                              })
                            }
                          >
                            <ExternalLink className="mr-2 h-4 w-4" />
                            {t("profile.microsoftLoginLink")}
                          </Button>
                          <div className="text-muted-foreground mt-4 flex items-center justify-center gap-2 text-sm">
                            <Loader2 className="text-primary h-4 w-4 animate-spin" />
                            {t("profile.microsoftLoginWaiting")}
                          </div>
                        </div>
                      )}
                      {msaError && (
                        <div className="text-destructive bg-destructive/10 animate-in fade-in mt-2 rounded-md p-2 text-center text-sm duration-150">
                          {t("profile.microsoftLoginError")}: {msaError}
                        </div>
                      )}
                    </div>
                  </TabsContent>
                </div>
              </Tabs>
            </DialogContent>
          </Dialog>

          {selectedProfileId && (
            <Button
              variant="destructive"
              size="icon"
              title={t("profile.deleteTooltip")}
              onClick={() =>
                useLauncherStore.getState().removeProfile(selectedProfileId)
              }
              className="hover:bg-destructive/90 animate-in fade-in zoom-in-95 transition-all duration-150 hover:scale-105 hover:shadow-md active:scale-95"
            >
              <Trash2 className="h-4 w-4" />
            </Button>
          )}
        </div>
      </div>
    </div>
  );
};
