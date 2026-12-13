import { useEffect } from "react";

import { About } from "@/features/about/About";
import { UpdateCheck } from "@/features/updates/UpdateCheck";
import { onOpenAbout } from "@/shared/ipc/client";
import {
  askForAbout,
  putAboutAway,
  useAboutAsked,
} from "@/shared/ui/aboutAsked";

/**
 * The panel saying what the application is, up while somebody has asked for it: from the
 * application menu on macOS, or from the settings on every system, which ask through
 * `aboutAsked.ts`.
 *
 * Drawn beside the shell rather than inside it, since nothing it shows comes from the shell, and
 * it hands the panel the updates' look for a newer version, which one feature cannot draw inside
 * another's. It covers the window as every panel does (`useCovering.ts`), so the shell, counting
 * it among them, neither listens nor is reached while it is up. The menu's item is heard whatever
 * is on the screen, the welcome included: a person asking what the application is has not
 * finished anything by asking.
 */
export function AboutWhenAsked() {
  const asked = useAboutAsked();

  useEffect(() => {
    let stopListening: (() => void) | null = null;
    let listening = true;
    void onOpenAbout(askForAbout)
      .then((stop) => {
        if (listening) stopListening = stop;
        else stop();
      })
      .catch(() => {
        /* The menu cannot reach this window; the settings still open the panel. */
      });
    return () => {
      listening = false;
      stopListening?.();
    };
  }, []);

  return asked ? <About check={<UpdateCheck />} onClose={putAboutAway} /> : null;
}
