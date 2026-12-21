import type { Translator } from "@/shared/i18n";

/**
 * Every word a row and its menu show, translated once for the whole list: the row draws, it does
 * not translate. A reason for stopping that this build has no words for reads as the one that says
 * the least.
 */
export type RowWords = {
  placeholder: string;
  markRead: string;
  markUnread: string;
  tryAgain: string;
  explanations: Record<string, string>;
  noSubject: string;
  unknownSender: string;
  /**
   * The line a screen reader says for the mailbox a message is in. The row shows the name alone,
   * which beside the sender and the date tells the eye what it is; heard among the rest of the
   * row, a name alone could be anybody's.
   */
  mailboxLine: (name: string) => string;
  menu: RowMenuWords;
};

export function rowWords(t: Translator): RowWords {
  return {
    placeholder: t("list.loadingRow"),
    markRead: t("list.markRead"),
    markUnread: t("list.markUnread"),
    tryAgain: t("list.tryAgain"),
    explanations: {
      messageIsNotThere: t("list.stopped.messageIsNotThere"),
      folderIsNotThere: t("list.stopped.folderIsNotThere"),
      nowhereToKeepDeletedMail: t("list.stopped.nowhereToKeepDeletedMail"),
      theServerRefused: t("list.stopped.theServerRefused"),
    },
    noSubject: t("list.noSubject"),
    unknownSender: t("list.unknownSender"),
    mailboxLine: (name) => t("list.mailbox", { mailbox: name }),
    menu: {
      forMessage: t("list.menuFor"),
      forChosen: t("list.menuForChosen"),
      moveTo: t("list.moveTo"),
      moveNowhere: t("list.moveNowhere"),
      markRead: t("list.markRead"),
      markUnread: t("list.markUnread"),
      archive: t("reading.archive"),
      throwAway: t("reading.delete"),
      deleteForGood: t("list.deleteForGood"),
    },
  };
}

/** The menu's words, handed over whole: the row draws, it does not translate. */
export type RowMenuWords = {
  forMessage: string;
  forChosen: string;
  moveTo: string;
  moveNowhere: string;
  markRead: string;
  markUnread: string;
  archive: string;
  throwAway: string;
  deleteForGood: string;
};
