import {
  attachDroppedByToken,
  attachDroppedFile,
  droppedFiles,
} from "@/shared/ipc/client";
import type { AttachingDto } from "@/shared/ipc/generated/AttachingDto";
import { systemHere } from "@/shared/platform";

/** Something dropped on a message from outside the window, as the disk names it. */
export type Dropped = {
  name: string;
  size: number;
  /** A folder has no bytes of its own, and is attached by nobody. */
  folder: boolean;
  /** Attaches it beside what the message holds already, named by its tokens. */
  attach: (beside: string[]) => Promise<AttachingDto>;
};

/**
 * Whether what is dragged is files from outside the window.
 *
 * WebKitGTK keeps files from the page and leaves "Files" out for it. What it does say of them is
 * that addresses are dragged and no text beside them, which a link always has.
 */
export function carriesFiles({ types }: DataTransfer): boolean {
  return (
    types.includes("Files") ||
    (systemHere() === "linux" &&
      types.includes("text/uri-list") &&
      !types.includes("text/plain"))
  );
}

/**
 * What was dropped, asked for while the drop is answered: afterwards the engine lets go of it.
 *
 * On Linux the core is asked, which the system hands the files past the engine; everywhere else
 * the page is handed them.
 */
export async function whatWasDropped(
  transfer: DataTransfer,
): Promise<Dropped[]> {
  if (systemHere() === "linux") {
    return (await droppedFiles()).map(({ token, name, bytes, folder }) => ({
      name,
      size: Number(bytes),
      folder,
      attach: (beside) => attachDroppedByToken(token, beside),
    }));
  }

  return Array.from(transfer.items).flatMap((item) => {
    const file = item.getAsFile();
    if (file === null) return [];

    // A document that is a folder underneath, as Pages can keep one, is still a folder to WebKit,
    // which hands it over packed into an archive: that is a file like any other.
    const packed = file.type === "application/zip";
    const folder = item.webkitGetAsEntry()?.isDirectory ?? false;
    return [
      {
        name: file.name,
        size: file.size,
        folder: folder && !packed,
        attach: (beside: string[]) => attachDroppedFile(file, beside),
      },
    ];
  });
}
