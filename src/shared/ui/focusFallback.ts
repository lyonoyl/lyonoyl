import { createContext } from "react";

/**
 * Where the focus goes when a panel closes and the control it was opened from is gone: a folder's
 * row taken out of the sidebar while the folder's panel was up. Without it the focus falls to the
 * document itself, and the next Tab starts again from the top of the window.
 *
 * The part of the window the panel was opened from provides it, since only that part knows which
 * of its controls stands where the one that went was.
 */
export const FocusFallback = createContext<(() => void) | null>(null);
