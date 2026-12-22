import { Check, Copy } from "lucide-react";
import { useEffect, useState } from "react";

import { useI18n } from "@/shared/i18n";
import { Button } from "@/shared/ui/primitives/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/shared/ui/primitives/tooltip";

/** How long the button says the link is copied, in milliseconds, before it offers to copy again. */
export const COPIED_MS = 2000;

/**
 * The button beside the address the panel asking about a link shows, which puts the whole address
 * on the clipboard, as that panel shows it.
 *
 * Its name and its hint say what pressing does. Once pressed, a tick takes the place of its icon and
 * the hint says the link is copied, for a moment, and a screen reader hears the same. Where the
 * clipboard refuses, the panel is told and says so: somebody pasting later must not find something
 * else there than what they copied.
 *
 * Written through the web view's own clipboard, which writes text on a press without asking.
 */
export function CopyLink({
  address,
  onCopied,
}: {
  address: string;
  /** Told whether the address is on the clipboard now, once the clipboard has answered. */
  onCopied: (copied: boolean) => void;
}) {
  const { t } = useI18n();
  const [copied, setCopied] = useState(false);
  const [hinted, setHinted] = useState(false);

  useEffect(() => {
    if (!copied) return;
    const offered = window.setTimeout(() => setCopied(false), COPIED_MS);
    return () => window.clearTimeout(offered);
  }, [copied]);

  const copy = () => {
    // Asked in the press itself: an engine writes the clipboard for a press, and for nothing later.
    let writing: Promise<void>;
    try {
      writing = navigator.clipboard.writeText(address);
    } catch {
      writing = Promise.reject(new Error("no clipboard"));
    }
    writing.then(
      () => {
        setCopied(true);
        onCopied(true);
      },
      () => {
        setCopied(false);
        onCopied(false);
      },
    );
  };

  return (
    <>
      <Tooltip open={copied || hinted} onOpenChange={setHinted}>
        <TooltipTrigger asChild>
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label={t("link.copy")}
            className="shrink-0"
            onClick={copy}
          >
            {copied ? <Check aria-hidden="true" /> : <Copy aria-hidden="true" />}
          </Button>
        </TooltipTrigger>
        <TooltipContent collisionPadding={8}>
          {copied ? t("link.copied") : t("link.copy")}
        </TooltipContent>
      </Tooltip>
      <span role="status" className="sr-only">
        {copied ? t("link.copied") : ""}
      </span>
    </>
  );
}
