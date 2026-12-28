import { useCallback, useEffect, useRef, useState } from "react";

import { openLink } from "@/shared/ipc/client";
import type { LinkAsked } from "@/shared/ipc/generated/LinkAsked";
import type { Asked } from "@/shared/ui/LinkConfirmation";

/**
 * What becomes of a link somebody followed in a message, wherever the message is drawn.
 *
 * It is asked about, or opened at once where the person turned the question off. A link that
 * pretends to lead somewhere else is asked about whatever they turned off, and so is one that could
 * not be opened: the question is where that is said, and where it is tried again.
 *
 * One hook for every place a message is drawn in, because they must agree: a place that opened a
 * link the others ask about would be the door they hold shut.
 */
export function useLinkQuestion(askBeforeLinks: boolean) {
  const [asked, setAsked] = useState<Asked | null>(null);

  /** As the setting stands when a link is followed, so that what follows one is set up once. */
  const asks = useRef(askBeforeLinks);
  useEffect(() => {
    asks.current = askBeforeLinks;
  });

  const follow = useCallback((link: LinkAsked) => {
    if (asks.current || link.alwaysAsked) {
      setAsked({ link, failed: false, canBeTurnedOff: !link.alwaysAsked });
      return;
    }

    openLink(link.name).catch(() =>
      // Never in place of a question already up: the answer to that one is on its way.
      setAsked((up) => up ?? { link, failed: true, canBeTurnedOff: false }),
    );
  }, []);

  return {
    asked,
    follow,
    onCancel: () => setAsked(null),
    onFailed: () => setAsked((up) => up && { ...up, failed: true }),
  };
}
