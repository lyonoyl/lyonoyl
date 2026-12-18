import { Mail } from "lucide-react";
import { useId, type FormEvent, type ReactNode } from "react";

import type { ThroughTheBrowser } from "@/entities/account";
import { inOrderOfNames } from "@/entities/group";
import { useI18n } from "@/shared/i18n";
import { Chooser } from "@/shared/ui/Chooser";
import { cn } from "@/shared/ui/cn";
import { Button } from "@/shared/ui/primitives/button";

import { Field } from "./Field";
import { THROUGH_THE_BROWSER } from "./providers";
import { SignInFailure, SigningIn } from "./SigningIn";
import type { SignInState } from "./useSignIn";

/** What the first screen can have chosen: a provider signed in to in the browser, or any other server. */
export type Chosen = ThroughTheBrowser | "other";

/**
 * The first screen of adding an account, in a build that signs in to a provider in the browser:
 * where the mail is.
 *
 * Each such provider is a tile with its own mark, since its mark is what a person looks for, and
 * every other mailbox is the last tile, with the form for a password behind it. Continue signs in
 * with the provider chosen, or goes on to that form.
 *
 * No tile is chosen as the screen opens, and Continue waits for one: a choice made for the person
 * is a page of Google's opening for somebody whose mail is somewhere else. Choosing moves nothing
 * on the screen: what is said only for a sign-in keeps its room, unseen, while it does not apply.
 */
export function ChooseProvider({
  offered,
  chosen,
  onChoose,
  groups,
  group,
  onGroup,
  signIn,
  onContinue,
  onStop,
  secretsInAFile,
}: {
  /** The providers this build signs in to in the browser, in the order they are offered. */
  offered: readonly ThroughTheBrowser[];
  /** The tile chosen, or `null` until one is. */
  chosen: Chosen | null;
  onChoose: (chosen: Chosen) => void;
  /** The groups the mailbox can go into, or `null` while there is nothing to offer. */
  groups: ReadonlyArray<{ id: string; name: string }> | null;
  /** The group it goes into, or `null` for none. */
  group: string | null;
  onGroup: (group: string | null) => void;
  signIn: SignInState;
  onContinue: () => void;
  onStop: () => void;
  /** Where a refusal about the secrets has to say they are. */
  secretsInAFile: boolean;
}) {
  const { t, language } = useI18n();
  const signingIn = signIn.status === "signingIn";
  /** Whether the tile chosen signs in in the browser. */
  const inTheBrowser = chosen !== null && chosen !== "other";
  /** Whose line about the browser is shown, or holds its room while none applies. */
  const how: ThroughTheBrowser | undefined = inTheBrowser ? chosen : offered[0];

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (signingIn || chosen === null) return;
    onContinue();
  };

  return (
    <form
      className="pane-column my-auto flex w-full flex-col gap-6 py-8 [--column:36rem] [--gutter:2rem]"
      onSubmit={submit}
      aria-labelledby="account-choose-title"
    >
      <header className="flex flex-col gap-2">
        <h1
          id="account-choose-title"
          className="text-xl font-semibold tracking-tight"
        >
          {t("account.title")}
        </h1>
        <p className="text-sm text-muted-foreground">
          {t("account.chooseIntro")}
        </p>
      </header>

      {/* Nothing here changes while the browser is out: the sign-in under way is for the tile and
          the group chosen when it began. */}
      <fieldset className="flex flex-col gap-4" disabled={signingIn}>
        <div
          role="radiogroup"
          aria-label={t("account.providers")}
          className="flex flex-col gap-2"
        >
          {offered.map((way) => {
            const { Mark, name, holds } = THROUGH_THE_BROWSER[way];
            return (
              <Tile
                key={way}
                chosen={chosen === way}
                onChoose={() => onChoose(way)}
                mark={<Mark className="size-6 shrink-0" />}
                name={t(name)}
                holds={t(holds)}
              />
            );
          })}
          <Tile
            chosen={chosen === "other"}
            onChoose={() => onChoose("other")}
            mark={
              <Mail
                aria-hidden="true"
                className="size-6 shrink-0 text-muted-foreground"
              />
            }
            name={t("account.otherServer")}
            holds={t("account.otherServerHolds")}
          />
        </div>

        {/* Said before the press rather than after it: the next thing to happen is a page of the
            provider's opening in another window, and a person not told so takes it for something
            that went wrong. With the other tile chosen, or none, the line is there and unseen, and
            unheard: its room stays, so the group and the button under it stay where they were. */}
        {how !== undefined && (
          <p
            className={cn(
              "text-xs text-muted-foreground",
              !inTheBrowser && "invisible",
            )}
            aria-hidden={!inTheBrowser}
          >
            {t(THROUGH_THE_BROWSER[how].how)}
          </p>
        )}

        {/* Asked here whichever tile is chosen, and only here: the form behind the last tile does
            not ask again. Only where there is a group to put the mailbox in. */}
        {groups !== null && groups.length > 0 && (
          <Field id="choose-group" label={t("account.chooseGroup")}>
            <Chooser
              label={t("account.chooseGroup")}
              value={group}
              options={[
                { value: null, label: t("account.chooseGroupNone") },
                ...inOrderOfNames(groups, language).map((one) => ({
                  value: one.id,
                  label: one.name,
                  dir: "auto" as const,
                })),
              ]}
              onChoose={onGroup}
            />
          </Field>
        )}
      </fieldset>

      <div className="flex flex-col gap-2">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
          <Button type="submit" disabled={signingIn || chosen === null}>
            {t("account.chooseNext")}
          </Button>
          {signingIn && (
            <Button type="button" variant="outline" onClick={onStop}>
              {t("account.signingInStop")}
            </Button>
          )}
        </div>
        {/* Under the buttons: what the sign-in is doing, or why it failed. Its line is held while
            there is neither, so nothing on the screen moves when one comes. */}
        <div className="min-h-5">
          <SigningIn waiting="account.signingIn" shown={signingIn} />
          {signIn.status === "failed" && (
            // The failure is the sign-in's, so it is seen only while a tile that signs in is chosen;
            // with the other one chosen its room stays, unseen and unheard, as the line about the
            // browser's does, and choosing moves nothing.
            <div
              className={cn(!inTheBrowser && "invisible")}
              aria-hidden={!inTheBrowser}
            >
              <SignInFailure
                failure={signIn.failure}
                failed="account.couldNotSignIn"
                secretsInAFile={secretsInAFile}
              />
            </div>
          )}
        </div>
      </div>
    </form>
  );
}

/**
 * One answer to where the mail is: a mark, a name, and under it what a person finds there.
 *
 * Named by the name alone, with the line under it as its description, so a screen reader says
 * "Google" and then what it holds rather than both run together as one name.
 */
function Tile({
  chosen,
  onChoose,
  mark,
  name,
  holds,
}: {
  chosen: boolean;
  onChoose: () => void;
  mark: ReactNode;
  name: string;
  holds: string;
}) {
  const id = useId();

  return (
    <button
      type="button"
      role="radio"
      aria-checked={chosen}
      aria-labelledby={`${id}-name`}
      aria-describedby={`${id}-holds`}
      onClick={onChoose}
      className={cn(
        "flex w-full items-center gap-3 rounded-lg border px-4 py-3 text-start transition-colors outline-none focus-visible:ring-3 focus-visible:ring-ring/50 disabled:opacity-50",
        chosen
          ? "border-transparent bg-muted ring-2 ring-ring"
          : "border-border hover:bg-muted/60",
      )}
    >
      {mark}
      <span className="flex min-w-0 flex-col">
        <span id={`${id}-name`} className="text-sm font-medium">
          {name}
        </span>
        <span id={`${id}-holds`} className="text-xs text-muted-foreground">
          {holds}
        </span>
      </span>
    </button>
  );
}
