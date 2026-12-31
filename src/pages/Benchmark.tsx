import { useState } from 'react'
import { AsciiBar, Button, Caption, Label, Stat } from '@/ui'
import { ArrowLeft, Gauge, RefreshCw } from '@/ui/pixel-icons'
import { api, duration, size, type CalibrationProfile } from '@/lib/api'

const gib = (bytes: number) => `${(bytes / (1024 ** 3)).toFixed(1)} GB`

export function Benchmark({ profile, onBack, onComplete }: {
  profile: CalibrationProfile | null
  onBack: () => void
  onComplete: (profile: CalibrationProfile) => void
}) {
  const [running, setRunning] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const run = async () => {
    setRunning(true)
    setError(null)
    try {
      const result = await api.benchmark()
      onComplete(result)
    } catch (reason) {
      setError(String(reason))
    } finally {
      setRunning(false)
    }
  }

  return (
    <div className="mx-auto grid w-full max-w-4xl content-start gap-6 overflow-y-auto px-8 py-8">
      <div className="flex items-center gap-3">
        <Button size="sm" onClick={onBack}><ArrowLeft className="size-3.5" /> Back</Button>
        <span className="flex-1" />
        <Caption>PERMAFROST / HARDWARE</Caption>
      </div>

      <section className="grid gap-3">
        <div className="flex items-center gap-3">
          <Gauge className="size-6 text-muted-foreground" aria-hidden="true" />
          <h1 className="text-xl font-bold">Hardware benchmark</h1>
        </div>
        <p className="max-w-2xl text-sm leading-relaxed text-muted-foreground">
          Permafrost tests thread scaling with generated files, checks available memory and saves
          a hardware profile. It does not choose or change Frost, Deep Freeze or Absolute Zero.
          No game folders or personal files are read.
        </p>
        <div className="flex flex-wrap items-center gap-3">
          <Button variant="primary" disabled={running} onClick={() => void run()}>
            <RefreshCw className={running ? 'size-3.5 animate-spin' : 'size-3.5'} />
            {running ? 'Benchmarking…' : profile ? 'Run benchmark again' : 'Run benchmark'}
          </Button>
          {running ? <Caption>Testing several thread counts with the same verified workload</Caption> : null}
        </div>
        {running ? <AsciiBar fraction={null} cells={32} showPct={false} /> : null}
        {error ? <p role="alert" className="text-xs text-destructive">{error}</p> : null}
      </section>

      {profile ? (
        <section className="grid gap-4">
          <Label>Detected hardware and recommended settings</Label>
          <div className="kryo-radius grid gap-3 border border-border bg-card p-4 sm:grid-cols-2 lg:grid-cols-5">
            <Stat label="Recommended threads" value={String(profile.recommendedThreads)} />
            <Stat label="Memory budget" value={gib(profile.recommendedMemoryBytes)} />
            <Stat label="Logical CPU threads" value={String(profile.cpuLogicalThreads)} />
            <Stat label="Installed RAM" value={gib(profile.totalMemoryBytes)} />
            <Stat label="Available RAM at test" value={gib(profile.availableMemoryBytes)} />
          </div>
          <div className="kryo-radius grid gap-2 border border-border bg-card p-4">
            <div className="flex items-center justify-between gap-3">
              <Label>GPU acceleration</Label>
              <span className="text-xs text-muted-foreground">{profile.gpuAccelerationSupported ? 'Supported' : 'Not available in this build'}</span>
            </div>
            <Caption>The current compression pipeline does not include GPU-accelerated codecs. The benchmark will not claim or enable GPU acceleration.</Caption>
          </div>
          <div className="flex items-baseline justify-between gap-3">
            <Label>CPU thread scaling</Label>
            <Caption>{profile.generatedFiles} generated files · {size(profile.generatedBytes)}</Caption>
          </div>
          <div className="kryo-radius overflow-hidden border border-border bg-card">
            <table className="w-full text-left text-xs">
              <thead className="text-muted-foreground">
                <tr className="border-b border-border">
                  <th scope="col" className="px-4 py-3 font-normal">Threads</th>
                  <th scope="col" className="px-4 py-3 text-right font-normal">Throughput</th>
                  <th scope="col" className="px-4 py-3 text-right font-normal">Time</th>
                  <th scope="col" className="px-4 py-3 text-right font-normal">Verification</th>
                </tr>
              </thead>
              <tbody>
                {profile.results.map((result) => (
                  <tr key={result.threads} className="border-b border-border last:border-0">
                    <td className="px-4 py-3 font-bold">
                      {result.threads}
                      {result.threads === profile.recommendedThreads ? <span className="ml-2 text-muted-foreground">Recommended</span> : null}
                    </td>
                    <td className="px-4 py-3 text-right tabular-nums">{result.throughputMibS.toFixed(1)} MiB/s</td>
                    <td className="px-4 py-3 text-right tabular-nums text-muted-foreground">{duration(result.seconds)}</td>
                    <td className="px-4 py-3 text-right">{result.verified ? 'Passed' : 'Failed'}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <Caption>Thread count is selected by measured throughput on a fixed Deep Freeze workload. The selected compression level remains entirely under the user's control. Available RAM is sampled when the profile is created; actual free memory is checked during freezing.</Caption>
        </section>
      ) : (
        <div className="kryo-radius border border-dashed border-border px-5 py-8 text-center">
          <Caption>No hardware profile yet.</Caption>
        </div>
      )}
    </div>
  )
}
