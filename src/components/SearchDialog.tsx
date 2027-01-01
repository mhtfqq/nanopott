import { CheckCircle, Circle, SpinnerGap } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import { useText } from "../i18n";
import type { ProgressUpdate } from "../types";
import { formatBytes } from "../utils";
import { Button, Dialog, Notice, ProgressBar } from "./ui";

export type SearchStep = "duplicates" | "similar";

/** One search for duplicates or similar shots, from the click until the dialog is closed. */
export interface SearchRun {
  kind: SearchStep;
  /** Similar shots are searched after the duplicates, which then need no second look. */
  steps: SearchStep[];
  photoCount: number;
  result:
    | { kind: "running"; step: SearchStep }
    | { kind: "done"; extraCopies: number; wastedBytes: number; groups: number; grouped: number }
    | { kind: "stopped" }
    | { kind: "failed"; message: string };
}

interface SearchDialogProps {
  run: SearchRun;
  progress: ProgressUpdate | null;
  onStop: () => void;
  onClose: () => void;
}

export function SearchDialog({ run, progress, onStop, onClose }: SearchDialogProps) {
  const t = useText();
  const s = t.search;
  const { result } = run;
  const running = result.kind === "running";
  const [stopping, setStopping] = useState(false);
  const found =
    result.kind === "done" && (run.kind === "similar" ? result.groups : result.extraCopies) > 0;

  return (
    <Dialog
      title={running ? s.running[run.kind] : result.kind === "done" ? s.done : s[result.kind]}
      onClose={running ? undefined : onClose}
      footer={
        running ? (
          <Button
            disabled={stopping}
            onClick={() => {
              setStopping(true);
              onStop();
            }}
          >
            {stopping ? t.toast.stopping : t.common.stop}
          </Button>
        ) : (
          <Button tone={found ? "primary" : "secondary"} onClick={onClose}>
            {found ? s.showResults : t.common.close}
          </Button>
        )
      }
    >
      <div className="space-y-5">
        {result.kind === "running" && (
          <>
            <p className="text-sm text-zinc-300 leading-relaxed">{s.intro(run.photoCount)}</p>
            <ol className="space-y-4">
              {run.steps.map((step) => (
                <Step
                  key={step}
                  step={step}
                  state={
                    step === result.step
                      ? "active"
                      : run.steps.indexOf(step) < run.steps.indexOf(result.step)
                        ? "done"
                        : "waiting"
                  }
                  progress={progress}
                />
              ))}
            </ol>
          </>
        )}
        {result.kind === "done" && (
          <>
            <Notice tone={found ? "good" : "info"}>
              {run.kind === "similar" ? (
                <p>{s.foundSimilar(result.groups, result.grouped)}</p>
              ) : (
                <p>{s.foundDuplicates(result.extraCopies, formatBytes(result.wastedBytes))}</p>
              )}
            </Notice>
            {run.kind === "similar" && result.extraCopies > 0 && (
              <p className="text-sm text-zinc-300 leading-relaxed">
                {s.copiesLeftOut(result.extraCopies)}
              </p>
            )}
            {found && (
              <p className="text-sm text-zinc-300 leading-relaxed">{s.nextStep[run.kind]}</p>
            )}
          </>
        )}
        {result.kind === "stopped" && <Notice tone="warn">{s.stoppedText}</Notice>}
        {result.kind === "failed" && (
          <Notice tone="bad">
            <p className="break-words select-text">{result.message}</p>
          </Notice>
        )}
      </div>
    </Dialog>
  );
}

function Step({
  step,
  state,
  progress,
}: {
  step: SearchStep;
  state: "waiting" | "active" | "done";
  progress: ProgressUpdate | null;
}) {
  const s = useText().search;
  const current = progress?.current ?? 0;
  const total = progress?.total ?? 0;
  const secondsLeft = useSecondsLeft(state === "active", current, total);
  const look = "shrink-0 mt-0.5";
  return (
    <li className="flex gap-3" aria-current={state === "active" ? "step" : undefined}>
      {state === "done" && (
        <CheckCircle size={18} weight="fill" className={`${look} text-emerald-400`} aria-hidden />
      )}
      {state === "active" && (
        <SpinnerGap size={18} className={`${look} text-amber-400 animate-spin`} aria-hidden />
      )}
      {state === "waiting" && (
        <Circle size={18} className={`${look} text-zinc-600`} aria-hidden />
      )}
      <div className="flex-1 min-w-0 space-y-1.5">
        {state === "active" ? (
          <ProgressBar label={s.step[step]} current={current} total={total} />
        ) : (
          <p className={`text-sm ${state === "done" ? "text-zinc-300" : "text-zinc-500"}`}>
            {s.step[step]}
          </p>
        )}
        {state === "active" && (
          <p className="text-xs text-zinc-400 leading-relaxed">
            {secondsLeft === null ? s.stepText[step] : s.timeLeft(secondsLeft)}
          </p>
        )}
      </div>
    </li>
  );
}

const MIN_SECONDS_FOR_ESTIMATE = 3;

/** `null` until enough was done to tell. */
function useSecondsLeft(active: boolean, current: number, total: number): number | null {
  const start = useRef<number | null>(null);
  const counting = active && total > 0;
  useEffect(() => {
    start.current = counting ? performance.now() : null;
  }, [counting]);
  if (!counting || start.current === null || current === 0) return null;
  const seconds = (performance.now() - start.current) / 1000;
  if (seconds < MIN_SECONDS_FOR_ESTIMATE) return null;
  const left = Math.ceil((seconds / current) * (total - current));
  // Steps of five seconds, so that the text does not change all the time
  return left > 10 ? Math.ceil(left / 5) * 5 : left;
}
