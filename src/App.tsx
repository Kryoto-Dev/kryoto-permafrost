import { useCallback, useEffect, useRef, useState } from 'react'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { Maximize2, Minus, X } from '@/ui/pixel-icons'
import { CornerMark } from '@/ui/ascii/KryoMark'
import { api, type CalibrationProfile, type Inspection, type Job, type LogEntry, type Machine, type Report, type Saved, type Status, type PendingFreeze } from '@/lib/api'
import { Start } from '@/pages/Start'
import { Benchmark } from '@/pages/Benchmark'
import { Prepare } from '@/pages/Prepare'
import { Freezing } from '@/pages/Freezing'
import { Result } from '@/pages/Result'
import { LeavingNotice } from '@/pages/LeavingNotice'

type View =
  | { page: 'start' }
  | { page: 'prepare'; folder: string; inspection: Inspection }
  | { page: 'freezing'; job: Job; kryotoSize: string | null }
  | { page: 'result'; report: Report; title: string; kryotoSize: string | null }
  | { page: 'benchmark' }

const IDLE: Status = {
  running: true, stage: 'scanning', done: 0, total: 0, packed: 0, original: 0, repeated: 0,
  blocksDone: 0, blocksTotal: 0, detail: '', paused: false, then: 'nothing', seconds: 0, cancelled: false, report: null, error: null,
}

export function App() {
  /** The logo's light hops each time the pointer comes over the bar. */
  const [hovers, setHovers] = useState(0)
  const [view, setView] = useState<View>({ page: 'start' })
  const [machine, setMachine] = useState<Machine | null>(null)
  const [calibrationProfile, setCalibrationProfile] = useState<CalibrationProfile | null>(null)
  const [calibrating, setCalibrating] = useState(true)
  const [calibrationError, setCalibrationError] = useState<string | null>(null)
  const [saved, setSaved] = useState<Saved>({})
  const [pendingFreeze, setPendingFreeze] = useState<PendingFreeze | null>(null)
  const [status, setStatus] = useState<Status>(IDLE)
  const [hovering, setHovering] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const page = useRef(view.page)
  const calibrationStarted = useRef(false)
  page.current = view.page

  useEffect(() => {
    void api.machine().then(setMachine)
    void api.loadState().then(setSaved)
    if (!calibrationStarted.current) {
      calibrationStarted.current = true
      setCalibrating(true)
      void api.ensureCalibration()
        .then((profile) => {
          setCalibrationProfile(profile)
          setCalibrationError(null)
        })
        .catch((reason) => setCalibrationError(String(reason)))
        .finally(() => setCalibrating(false))
    }
    void api.pendingFreeze().then(async (pending) => {
      setPendingFreeze(pending)
      const note = await api.interrupted()
      if (!pending && note) {
        setError(`Permafrost was closed while it was freezing ${note}. The unfinished job could not be restored, so choose the same folder to prepare a new run.`)
      }
    }).catch((reason) => setError(`Could not check for an unfinished freeze: ${String(reason)}`))
  }, [])

  const save = useCallback((next: Saved) => {
    setSaved(next)
    void api.saveState(next)
  }, [])

  const open = useCallback(async (folder: string) => {
    setBusy(true)
    setError(null)
    try {
      const inspection = await api.inspect(folder)
      setView({ page: 'prepare', folder, inspection })
    } catch (e) {
      setError(String(e))
    }
    setBusy(false)
  }, [])

  useEffect(() => {
    const stop = getCurrentWebview().onDragDropEvent((event) => {
      if (page.current !== 'start' || calibrating) return
      if (event.payload.type === 'enter' || event.payload.type === 'over') setHovering(true)
      else setHovering(false)
      if (event.payload.type === 'drop' && event.payload.paths[0]) void open(event.payload.paths[0])
    })
    return () => void stop.then((f) => f())
  }, [open, calibrating])

  // While freezing, ask the native side how it is going.
  const freezing = view.page === 'freezing' ? view : null
  useEffect(() => {
    if (!freezing) return
    let alive = true
    const tick = async () => {
      const now = await api.status()
      if (!alive) return
      setStatus(now)
      if (now.report) {
        const entry: LogEntry = {
          title: freezing.job.title,
          level: freezing.job.level,
          original: now.report.original,
          output: now.report.totalOutput,
          seconds: now.report.seconds,
          date: new Date().toISOString(),
          folder: freezing.job.outDir,
          setup: now.report.setup,
        }
        save({
          ...saved,
          repacker: freezing.job.repacker,
          website: freezing.job.website,
          outDir: freezing.job.outDir,
          level: freezing.job.level,
          memoryGb: freezing.job.memoryGb,
          threads: freezing.job.threads,
          log: [entry, ...(saved.log ?? [])].slice(0, 100),
        })
        setPendingFreeze(null)
        setView({ page: 'result', report: now.report, title: freezing.job.title, kryotoSize: freezing.kryotoSize })
      } else if (now.error) {
        setError(now.error)
        setView({ page: 'start' })
      } else if (now.cancelled) {
        setError('Freeze stopped. Your completed blocks and settings are saved; continue from the card below whenever you are ready.')
        setView({ page: 'start' })
      }
    }
    const timer = window.setInterval(() => void tick(), 400)
    return () => {
      alive = false
      window.clearInterval(timer)
    }
  }, [freezing, save, saved])

  const startFreeze = async (job: Job, kryotoSize: string | null) => {
    try {
      setStatus(IDLE)
      await api.start(job, kryotoSize)
      setPendingFreeze({ job, kryotoSize })
      setView({ page: 'freezing', job, kryotoSize })
    } catch (e) {
      setError(String(e))
      setView({ page: 'start' })
    }
  }

  const win = getCurrentWindow()
  const icon = 'grid size-7 place-items-center text-muted-foreground transition-colors hover:text-foreground'

  return (
    <main className="flex h-full flex-col bg-background text-foreground">
      <header onPointerEnter={() => setHovers((n) => n + 1)} className="drag flex h-11 shrink-0 items-center gap-3 border-b border-border px-4" onDoubleClick={() => void win.toggleMaximize()}>
        <CornerMark hovers={hovers} className="h-7" />
        <span className="text-xs text-muted-foreground">Permafrost</span>
        <span className="flex-1" />
        <div className="no-drag flex items-center gap-1">
          <button type="button" aria-label="Minimise" className={icon} onClick={() => void win.minimize()}><Minus className="size-4" aria-hidden="true" /></button>
          <button type="button" aria-label="Maximise" className={icon} onClick={() => void win.toggleMaximize()}><Maximize2 className="size-3.5" aria-hidden="true" /></button>
          <button type="button" aria-label="Close" className={icon} onClick={() => void win.close()}><X className="size-4" aria-hidden="true" /></button>
        </div>
      </header>

      {view.page === 'start' ? (
        <div className="min-h-0 flex-1 overflow-y-auto">
          <Start
            log={saved.log ?? []}
            hovering={hovering}
            busy={busy}
            error={error}
            calibrating={calibrating}
            calibrationError={calibrationError}
            onPick={(folder) => void open(folder)}
            onBenchmark={() => setView({ page: 'benchmark' })}
            pendingFreeze={pendingFreeze}
            onResume={(pending) => {
              setError(null)
              void startFreeze(pending.job, pending.kryotoSize)
            }}
            onDiscard={() => {
              void api.discardPendingFreeze().then(() => {
                setPendingFreeze(null)
                setError(null)
              }).catch((reason) => setError(String(reason)))
            }}
          />
        </div>
      ) : null}
      {view.page === 'benchmark' ? (
        <div className="min-h-0 flex-1 overflow-y-auto">
          <Benchmark
            profile={calibrationProfile}
            onBack={() => setView({ page: 'start' })}
            onComplete={(profile) => {
              setCalibrationProfile(profile)
              setCalibrationError(null)
            }}
          />
        </div>
      ) : null}
      {view.page === 'prepare' && machine ? (
        <Prepare folder={view.folder} inspection={view.inspection} machine={machine} saved={{
          ...saved,
          memoryGb: saved.memoryGb ?? (calibrationProfile ? Math.max(2, Math.floor(calibrationProfile.recommendedMemoryBytes / (1024 ** 3))) : undefined),
          threads: saved.threads ?? calibrationProfile?.recommendedThreads,
        }} onBack={() => setView({ page: 'start' })} onFreeze={(job, kryotoSize) => void startFreeze(job, kryotoSize)} />
      ) : null}
      {/* The page's two columns of panels, while this PC's memory and threads are being read. */}
      {view.page === 'prepare' && !machine ? (
        <div role="status" aria-label="Looking at this PC" className="mx-auto grid w-full max-w-5xl flex-1 content-start gap-4 px-6 py-5 lg:grid-cols-2">
          {['h-96', 'h-56', 'h-32', 'h-64'].map((height) => (
            <div key={height} className={`kryo-radius bg-card ${height}`} />
          ))}
        </div>
      ) : null}
      {view.page === 'freezing' ? <Freezing status={status} title={view.job.title} test={view.job.test} canHibernate={machine?.canHibernate ?? false} /> : null}
      {view.page !== 'freezing' ? <LeavingNotice /> : null}
      {view.page === 'result' ? <Result report={view.report} title={view.title} kryotoSize={view.kryotoSize} onAgain={() => setView({ page: 'start' })} /> : null}
    </main>
  )
}
