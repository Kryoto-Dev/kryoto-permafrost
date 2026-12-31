import { useEffect, useRef, useState } from 'react'
import { AsciiBar, Button, Caption, Dropdown, Spark, Stat } from '@/ui'
import { Check as CheckIcon } from '@/ui/pixel-icons'
import { duration, ratio, size, type Status, type Then } from '@/lib/api'
import { Blocks } from '@/ui/Blocks'
import { api } from '@/lib/api'
import { cn } from '@/lib/utils'

const STAGES = [
  { id: 'reading', label: 'Reading and finding repeats' },
  { id: 'compressing', label: 'Compressing' },
  { id: 'writing', label: 'Writing the setup' },
  { id: 'testing', label: 'Checking every byte' },
]

export function Freezing({ status, title, test, canHibernate }: { status: Status; title: string; test: boolean; canHibernate: boolean }) {
  const [then, setThen] = useState<Then>(status.then)
  const speeds = useRef<number[]>([])
  const last = useRef({ done: 0, at: Date.now(), stage: '' })
  const [speed, setSpeed] = useState(0)
  const [ratios, setRatios] = useState<number[]>([])

  useEffect(() => {
    const now = Date.now()
    const seconds = (now - last.current.at) / 1000
    if (last.current.stage !== status.stage) {
      last.current = { done: status.done, at: now, stage: status.stage }
      speeds.current = []
      setSpeed(0)
      return
    }
    if (seconds < 1) return
    const rate = Math.max(0, status.done - last.current.done) / seconds
    speeds.current = [...speeds.current.slice(-59), rate]
    last.current = { done: status.done, at: now, stage: status.stage }
    const recent = speeds.current.slice(-12)
    setSpeed(recent.reduce((a, b) => a + b, 0) / recent.length)
    if (status.stage === 'compressing' && status.total > 0 && status.done / status.total >= 0.08) {
      setRatios((r) => [...r.slice(-47), ratio(status.packed, status.done)])
    }
  }, [status])

  const compressing = status.stage === 'compressing'
  const share = status.total > 0 ? status.done / status.total : 0
  // What the compressor kept of what it has been fed, and what that makes of the whole game.
  const kept = status.done > 0 ? status.packed / status.done : 0
  const stored = Math.max(0, status.original - status.repeated)
  // The compressors hold data back before they write, so early on this reads low.
  const settled = compressing && share >= 0.08
  const projected = settled ? kept * stored : status.packed
  const overall = status.original > 0 ? projected / status.original : 0
  const left = speed > 0 ? (status.total - status.done) / speed : 0
  const stages = STAGES.filter((s) => test || s.id !== 'testing')
  const at = stages.findIndex((s) => s.id === status.stage)

  return (
    <div className="grid min-h-0 flex-1 grid-cols-[1fr_22rem]">
      <div className="flex min-h-0 min-w-0 flex-col gap-4 border-r border-border p-6">
        <Blocks done={status.blocksDone} total={status.blocksTotal} kept={compressing ? kept : stored > 0 ? status.packed / stored : 0} className="min-h-0 flex-1 overflow-hidden" />
        <p className="text-xs text-muted-foreground">
          {status.blocksTotal === 0
            ? 'Reading the folder. The blocks are planned once every repeat is found.'
            : 'One square is one block. White is what the repack keeps of it, on average.'}
        </p>
      </div>
      <div className="flex min-h-0 flex-col gap-5 overflow-y-auto p-6">
        <div className="grid gap-1">
          <Caption>{status.paused ? 'Paused' : 'Freezing'}</Caption>
          <h1 className="truncate text-xl font-bold" title={title}>{title}</h1>
        </div>

        <div className="grid gap-1">
          <Caption>{settled ? 'Heading for' : 'Size so far'}</Caption>
          <p className="text-4xl font-bold tabular-nums">{size(projected)}</p>
          <p className="text-xs tabular-nums text-muted-foreground">{settled ? `${(overall * 100).toFixed(1)}% of ${size(status.original)}` : status.original > 0 ? `of ${size(status.original)}` : 'Working it out'}</p>
        </div>

        <AsciiBar fraction={status.total > 0 ? share : null} cells={30} />

        <dl className="grid grid-cols-2 gap-x-4 gap-y-3">
          <Stat label="Ratio so far" value={settled ? `${(kept * 100).toFixed(1)}%` : null} />
          <Stat label="Written" value={size(status.packed)} />
          <Stat label="Repeated data" value={status.original > 0 ? size(status.repeated) : null} />
          <Stat label="Blocks" value={status.blocksTotal > 0 ? `${status.blocksDone} of ${status.blocksTotal}` : null} />
          <Stat label="Speed" value={speed > 0 ? `${size(speed)}/s` : null} />
          <Stat label="Time left" value={left > 0 && !status.paused ? duration(left) : null} />
          <Stat label="Elapsed" value={duration(status.seconds)} />
        </dl>

        {ratios.length > 1 ? (
          <div className="grid gap-1">
            <Caption>{`Ratio over time, ${Math.min(...ratios).toFixed(1)}% to ${Math.max(...ratios).toFixed(1)}%`}</Caption>
            <Spark samples={ratios} />
          </div>
        ) : null}

        <ol className="grid gap-1.5 text-xs">
          {stages.map((stage, i) => (
            <li key={stage.id} className={cn('flex items-center gap-2', i === at ? 'text-foreground' : 'text-muted-foreground')}>
              <span className="grid size-4 place-items-center">
                {i < at ? <CheckIcon className="size-3" aria-hidden="true" /> : <span className={cn('size-2.5', i === at ? 'bg-foreground' : 'bg-border')} />}
              </span>
              {stage.label}
            </li>
          ))}
        </ol>

        <p className="min-h-4 truncate text-xs text-muted-foreground" title={status.detail}>{status.detail}</p>

        <div className="mt-auto grid gap-1">
          <Caption>When it is done</Caption>
          <Dropdown
            value={then}
            onChange={(next) => {
              setThen(next)
              void api.then(next)
            }}
            label="When it is done"
            emphasis={then !== 'nothing'}
            options={[
              { value: 'nothing', label: 'Leave the PC on' },
              { value: 'shutDown', label: 'Shut down the PC' },
              ...(canHibernate ? [{ value: 'hibernate' as const, label: 'Hibernate the PC' }] : []),
            ]}
          />
          {then !== 'nothing' ? <p className="text-xs text-muted-foreground">You get a minute to stop it. If the freeze fails, the PC stays on.</p> : null}
        </div>

        <div className="grid gap-2">
          <Button onClick={() => void api.pause(!status.paused)}>
            {status.paused ? 'Resume' : 'Pause'}
          </Button>
        </div>
      </div>
    </div>
  )
}
