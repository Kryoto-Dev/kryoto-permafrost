import { useState } from 'react'
import { Button, Caption, Label } from '@/ui'
import { FolderOpen, Gauge } from '@/ui/pixel-icons'
import { api, duration, ratio, size, type LogEntry, type PendingFreeze } from '@/lib/api'
import { LEVELS } from '@/lib/levels'
import { cn } from '@/lib/utils'
import wordmark from '../../art/permafrost-wordmark.svg'

export function Start({ log, hovering, busy, error, calibrating, calibrationError, onPick, onBenchmark, pendingFreeze, onResume, onDiscard }: {
  log: LogEntry[]
  hovering: boolean
  busy: boolean
  error: string | null
  calibrating: boolean
  calibrationError: string | null
  onPick: (folder: string) => void
  onBenchmark: () => void
  pendingFreeze: PendingFreeze | null
  onResume: (pending: PendingFreeze) => void
  onDiscard: () => void
}) {
  const [picking, setPicking] = useState(false)
  const browse = async () => {
    setPicking(true)
    const folder = await api.pickFolder('Pick the game folder').catch(() => null)
    setPicking(false)
    if (folder) onPick(folder)
  }
  const saved = log.reduce((sum, e) => sum + Math.max(0, e.original - e.output), 0)

  return (
    <div className="mx-auto grid w-full max-w-4xl gap-8 px-8 py-10">
      {pendingFreeze ? (
        <section className="kryo-radius grid gap-3 border border-border bg-card p-5">
          <div className="grid gap-1">
            <Caption>Unfinished freeze</Caption>
            <Label>{pendingFreeze.job.title}</Label>
            <p className="text-xs text-muted-foreground">
              Permafrost saved this job and its settings. Continue from completed blocks without going through preparation again.
            </p>
          </div>
          <div className="flex flex-wrap gap-2">
            <Button variant="primary" onClick={() => onResume(pendingFreeze)}>Continue freezing</Button>
            <Button variant="outline" onClick={onDiscard}>Discard saved job</Button>
          </div>
        </section>
      ) : null}
      <div
        className={cn(
          'kryo-radius grid place-items-center gap-6 border border-dashed px-8 py-14 text-center transition-colors',
          hovering ? 'border-foreground bg-secondary' : 'border-border',
        )}
      >
        <img src={wordmark} alt="Permafrost" className="h-12 max-w-full" />
        <p className="max-w-md text-sm text-muted-foreground">
          Drop a game folder here. It comes out as one small setup that thaws the game back, bit for bit.
        </p>
        <Button variant="primary" size="lg" disabled={busy || picking || calibrating} onClick={() => void browse()}>
          <FolderOpen className="size-4" aria-hidden="true" />
          {busy ? 'Reading the folder' : calibrating ? 'Calibrating…' : 'Pick a folder'}
        </Button>
        <Button variant="outline" size="lg" disabled={busy || calibrating} onClick={onBenchmark}>
          <Gauge className="size-4" aria-hidden="true" />
          Benchmark
        </Button>
        {calibrating ? <p role="status" className="text-xs text-muted-foreground">First-run calibration is testing CPU thread scaling and checking RAM. No game files are used.</p> : null}
        {calibrationError ? <p role="alert" className="text-xs text-destructive">{calibrationError} Run Benchmark to try again.</p> : null}
        {error ? <p role="alert" className="text-xs text-destructive">{error}</p> : null}
      </div>

      {log.length > 0 ? (
        <section className="grid gap-3">
          <div className="flex items-baseline justify-between">
            <Label>Past repacks</Label>
            <Caption>{size(saved)} saved so far</Caption>
          </div>
          <div className="kryo-radius overflow-hidden bg-card">
            <table className="w-full text-left text-xs">
              <thead className="text-xs text-muted-foreground">
                <tr className="border-b border-border">
                  <th scope="col" className="px-4 py-2 font-normal">Game</th>
                  <th scope="col" className="px-4 py-2 font-normal">Mode</th>
                  <th scope="col" className="px-4 py-2 text-right font-normal">Original</th>
                  <th scope="col" className="px-4 py-2 text-right font-normal">Repack</th>
                  <th scope="col" className="px-4 py-2 text-right font-normal">Ratio</th>
                  <th scope="col" className="px-4 py-2 text-right font-normal">Took</th>
                </tr>
              </thead>
              <tbody>
                {log.slice(0, 8).map((entry) => (
                  <tr key={entry.date + entry.title} className="border-b border-border last:border-0">
                    <td className="max-w-56 truncate px-4 py-2">
                      <button type="button" className="hover:underline" title="Open the folder" onClick={() => void api.openFolder(entry.folder)}>
                        {entry.title}
                      </button>
                    </td>
                    <td className="px-4 py-2 text-muted-foreground">{LEVELS.find((l) => l.value === entry.level)?.label}</td>
                    <td className="px-4 py-2 text-right tabular-nums text-muted-foreground">{size(entry.original)}</td>
                    <td className="px-4 py-2 text-right tabular-nums">{size(entry.output)}</td>
                    <td className="px-4 py-2 text-right tabular-nums">{ratio(entry.output, entry.original).toFixed(1)}%</td>
                    <td className="px-4 py-2 text-right tabular-nums text-muted-foreground">{duration(entry.seconds)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>
      ) : null}
    </div>
  )
}
