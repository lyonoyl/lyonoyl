/**
 * How long is left, as a ring that drains and a number inside it.
 *
 * The notice takes itself away, and a thing that vanishes on its own without saying when is a
 * thing a person cannot plan around: they either hurry for no reason or lose the offer mid-reach.
 * The ring is the same clock the notice closes on, so what it shows cannot disagree with what
 * happens -- and when the clock stops, because somebody is reading this, the ring stops with it.
 */
export function Countdown({ left, of }: { left: number; of: number }) {
  const around = 2 * Math.PI * 9;

  return (
    <span className="relative grid size-7 shrink-0 place-items-center">
      <svg
        aria-hidden="true"
        viewBox="0 0 24 24"
        className="absolute inset-0 size-7 -rotate-90"
      >
        <circle
          cx="12"
          cy="12"
          r="9"
          fill="none"
          strokeWidth="2"
          className="stroke-border"
        />
        <circle
          cx="12"
          cy="12"
          r="9"
          fill="none"
          strokeWidth="2"
          strokeLinecap="round"
          strokeDasharray={around}
          strokeDashoffset={around * (1 - Math.max(0, left) / of)}
          className="stroke-muted-foreground transition-[stroke-dashoffset] duration-1000 ease-linear motion-reduce:transition-none"
        />
      </svg>
      <span className="text-[0.6875rem] tabular-nums">{Math.max(0, left)}</span>
    </span>
  );
}
