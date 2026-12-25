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
  flagged: string;
  tryAgain: string;
  explanations: Record<string, string>;
  noSubject: string;
  unknownSender: string;
  /**
   * The line a screen reader says for the mailbox a message is in. The row shows its address
   * alone, under the date, where a person knows their own address on sight; heard among the rest
   * of the row, an address alone could be the sender's.
   */
  mailboxLine: (address: string) => string;
  menu: RowMenuWords;
};

export function rowWords(t: Translator): RowWords {
  return {
    placeholder: t("list.loadingRow"),
    markRead: t("list.markRead"),
    markUnread: t("list.markUnread"),
    flagged: t("list.flagged"),
    tryAgain: t("list.tryAgain"),
    explanations: {
      messageIsNotThere: t("list.stopped.messageIsNotThere"),
      folderIsNotThere: t("list.stopped.folderIsNotThere"),
      nowhereToKeepDeletedMail: t("list.stopped.nowhereToKeepDeletedMail"),
      theServerRefused: t("list.stopped.theServerRefused"),
    },
    noSubject: t("list.noSubject"),
    unknownSender: t("list.unknownSender"),
    mailboxLine: (address) => t("list.mailbox", { mailbox: address }),
    menu: {
      forMessage: t("list.menuFor"),
      forChosen: t("list.menuForChosen"),
      moveTo: t("list.moveTo"),
      moveNowhere: t("list.moveNowhere"),
      markRead: t("list.markRead"),
      markUnread: t("list.markUnread"),
      flag: t("list.flag"),
      unflag: t("list.unflag"),
      archive: t("reading.archive"),
      junk: t("list.junk"),
      notJunk: t("list.notJunk"),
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
  flag: string;
  unflag: string;
  archive: string;
  junk: string;
  notJunk: string;
  throwAway: string;
  deleteForGood: string;
};
