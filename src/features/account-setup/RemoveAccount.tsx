import { CircleX } from "lucide-react";
import { useRef, useState } from "react";

import { describeError, type Translator } from "@/shared/i18n";
import { isCommandError, removeAccount } from "@/shared/ipc/client";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/shared/ui/primitives/alert-dialog";
import { Button } from "@/shared/ui/primitives/button";
import { Input } from "@/shared/ui/primitives/input";
import { Label } from "@/shared/ui/primitives/label";

/**
 * The way to take an account off this device, and the question asked before it goes.
 *
 * Asked in a dialog that wants the address typed back, and says nothing more. What follows cannot
 * be undone -- the mail, what it signs in with and anything waiting to be sent go with it -- and a
 * question answered by one more press is a question answered by the same slip that asked it.
 * Typing the address is nothing a hand does by accident, and it makes the person read which
 * account it is.
 *
 * The dialog stays up until the answer is in. Nothing closes it while the removal is on its way,
 * and a removal that failed keeps it open with the failure said inside: a dialog that closed after
 * a failure would read as a removal that happened.
 */
export function RemoveAccount({
  accountId,
  email,
  disabled,
  onRemoved,
  secretsInAFile,
  t,
}: {
  accountId: string;
  /** The address as it is stored, which is what has to be typed back. Never empty. */
  email: string;
  /** The form is in the middle of something, which is no moment to take its account away. */
  disabled: boolean;
  onRemoved?: (accountId: string) => void;
  /** Where a refusal about the secrets has to say they are. */
  secretsInAFile: boolean;
  t: Translator;
}) {
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState("");
  const [removing, setRemoving] = useState(false);
  /** Why the last attempt failed: a code from the core, or the bridge not answering at all. */
  const [failure, setFailure] = useState<CommandError | "bridge" | null>(null);
  const field = useRef<HTMLInputElement>(null);

  // Spaces carried in with a pasted address, and the case it was typed in, say nothing about
  // which account is meant, so neither stands between a person and the answer they gave.
  const confirmed = typed.trim().toLowerCase() === email.trim().toLowerCase();

  const remove = () => {
    if (!confirmed || removing) return;
    setRemoving(true);
    setFailure(null);

    removeAccount(accountId)
      .then(() => {
        setRemoving(false);
        setOpen(false);
        onRemoved?.(accountId);
      })
      .catch((reason: unknown) => {
        setRemoving(false);
        setFailure(isCommandError(reason) ? reason : "bridge");
        // Back in the field, where Enter tries again. The button that was pressed was disabled
        // for the attempt, and a disabled button lets the focus fall out of the dialog.
        field.current?.focus();
      });
  };

  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        // Not while the removal is on its way, whichever way out was tried. Closed then, the
        // dialog would say nothing about whether the account went.
        if (removing) return;
        setOpen(next);
        // Each asking starts empty. An address left typed from the last time is an answer given
        // before the question was read.
        if (next) {
          setTyped("");
          setFailure(null);
        }
      }}
    >
      <AlertDialogTrigger asChild>
        {/* Red from the palette being worn rather than a red of its own, so it stays the same
            warning in the light, in the dark and in every scheme. Quiet until it is pointed at:
            it is the last thing on the form, not the thing the form is for. */}
        <Button
          type="button"
          variant="ghost"
          disabled={disabled}
          className="text-destructive hover:bg-destructive/10 hover:text-destructive focus-visible:border-destructive/40 focus-visible:ring-destructive/20 aria-expanded:bg-destructive/10 aria-expanded:text-destructive dark:hover:bg-destructive/20"
        >
          {t("settings.removeAccount")}
        </Button>
      </AlertDialogTrigger>

      <AlertDialogContent
        // A title and a field to type into, and no paragraph under the title for a screen reader
        // to be pointed at.
        aria-describedby={undefined}
        // No key pressed in here reaches the window. The dialog is the only thing on the screen
        // while it is up, and a letter the window took as a shortcut -- `c` from the refusal
        // button -- would open a message behind it, under a question that then seems to be about
        // the message. Escape is not among them: the dialog takes that one before it gets here.
        onKeyDown={(event) => event.stopPropagation()}
        // Into the field rather than onto the refusal: the only way forward is typing, and Enter
        // there does nothing until the address matches.
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          field.current?.focus();
        }}
        // Taken here and no further. The window leaves the screen on Escape, and the key handed on
        // would close the whole form behind the dialog -- out from under a removal on its way.
        // Whether it closes the dialog is the same answer every other way out gets, above.
        onEscapeKeyDown={(event) => event.stopPropagation()}
      >
        {/* The primitive aligns its header left on a window this wide; the start of the line is
            the left in one language and the right in another. */}
        <AlertDialogHeader className="sm:group-data-[size=default]/alert-dialog-content:text-start">
          <AlertDialogTitle className="[overflow-wrap:anywhere]">
            {t("settings.removeAccountAsks", { email })}
          </AlertDialogTitle>
        </AlertDialogHeader>

        <div className="flex flex-col gap-1.5">
          <Label
            htmlFor="remove-account-address"
            className="leading-snug [overflow-wrap:anywhere]"
          >
            {t("settings.removeAccountTypeAddress", { email })}
          </Label>
          {/* Text rather than an email field: that one strips the spaces a person typed before
              the comparison ever sees them, and hands back a different string than is shown. */}
          <Input
            ref={field}
            id="remove-account-address"
            dir="ltr"
            type="text"
            inputMode="email"
            autoComplete="off"
            autoCapitalize="none"
            autoCorrect="off"
            spellCheck={false}
            readOnly={removing}
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
            onKeyDown={(event) => {
              if (event.key !== "Enter" || event.nativeEvent.isComposing) {
                return;
              }
              // Not a form of its own: React carries a submit out of the dialog to the account
              // form it was opened from, and that one would save the settings.
              event.preventDefault();
              remove();
            }}
          />
        </div>

        {failure !== null && (
          <div role="alert" className="flex items-start gap-2 text-sm">
            <CircleX
              aria-hidden="true"
              className="mt-0.5 size-4 shrink-0 text-destructive"
            />
            <span className="flex flex-col">
              <span className="text-destructive">
                {t("settings.removeAccountFailed")}
              </span>
              <span className="text-xs text-muted-foreground">
                {failure === "bridge"
                  ? t("error.bridgeUnavailable")
                  : describeError(failure, t, secretsInAFile)}
              </span>
            </span>
          </div>
        )}

        <AlertDialogFooter>
          <AlertDialogCancel disabled={removing}>
            {t("settings.removeAccountKeeps")}
          </AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={!confirmed || removing}
            onClick={(event) => {
              // Closed by the answer rather than by the press: the primitive closes on any press,
              // and a dialog gone before the core has answered cannot say that it refused.
              event.preventDefault();
              remove();
            }}
          >
            {removing
              ? t("settings.removeAccountRemoving")
              : t("settings.removeAccountConfirms")}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
