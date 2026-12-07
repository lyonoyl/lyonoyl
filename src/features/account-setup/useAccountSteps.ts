import { useEffect, useState } from "react";

import { throughTheBrowser, type ThroughTheBrowser } from "@/entities/account";
import { signInOffered } from "@/shared/ipc/client";

/**
 * The screens of adding an account: where the mail is, the three things a person knows, and the long
 * form. The first is there only in a build that signs in to a provider in the browser; without one
 * there is one way in, and a screen asking which would offer a choice of one.
 */
export type AccountStep = "choose" | "start" | "settings";

/**
 * Which screen of adding an account is showing, and the way back from it.
 *
 * The screens that exist and the arrow that walks back through them are one answer: an arrow back to
 * a screen this build does not offer, or none from a screen with another behind it, is the window
 * disagreeing with itself about where the person is. Both are worked out here from what the build
 * offers, read once as the window starts.
 */
export function useAccountSteps() {
  const [step, setStep] = useState<AccountStep>("start");
  const [offered, setOffered] = useState<readonly ThroughTheBrowser[]>([]);

  useEffect(() => {
    let active = true;
    signInOffered()
      .then((ways) => {
        if (active) setOffered(ways.filter(throughTheBrowser));
      })
      .catch(() => {
        // Nothing offered: the window adds accounts with a password, as it did before there was
        // anything else.
      });
    return () => {
      active = false;
    };
  }, []);

  const first: AccountStep = offered.length > 0 ? "choose" : "start";

  return {
    step,
    setStep,
    offered,
    /**
     * The screen the account screen opens on: the first, or, for an account already here, the long
     * form, which is where everything about it can be seen.
     */
    open: (reconnecting: boolean) =>
      setStep(reconnecting ? "settings" : first),
    /**
     * The arrow back, or `null` where there is nothing behind. An account already here opens on
     * its own screen, and an arrow from it would go to screens about adding one.
     */
    back: (reconnecting: boolean): (() => void) | null => {
      if (reconnecting) return null;
      if (step === "settings") return () => setStep("start");
      if (step === "start" && first === "choose")
        return () => setStep("choose");
      return null;
    },
  };
}
