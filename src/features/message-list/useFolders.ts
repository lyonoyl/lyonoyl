import { useEffect, useState } from "react";

import { getMailboxTree } from "@/shared/ipc/client";
import type { MailboxTreeDto } from "@/shared/ipc/generated/MailboxTreeDto";

/**
 * The folders, as the list's controls see them: read once, and again whenever the index changes.
 *
 * One reading for all of them, which is why this is a hook of its own: the row's menu, the reading
 * pane of several and the menu bar each say what archiving, moving and throwing away would do, and
 * each answering from a reading of its own is three answers that part company the moment a folder
 * is added. A reading that fails keeps the last one: folders read a moment ago are still the
 * account's folders.
 */
export function useFolders(generation: number): MailboxTreeDto | null {
  const [tree, setTree] = useState<MailboxTreeDto | null>(null);

  useEffect(() => {
    let current = true;
    getMailboxTree().then(
      (read) => {
        if (current) setTree(read);
      },
      () => {
        /* The last reading stands. */
      },
    );
    return () => {
      current = false;
    };
  }, [generation]);

  return tree;
}
