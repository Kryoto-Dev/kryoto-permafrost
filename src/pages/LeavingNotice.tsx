import { useEffect, useState } from 'react'
import { Button } from '@/ui'
import { api, type Leaving } from '@/lib/api'

/** The minute before the PC shuts down or hibernates, with a way to stop it. */
export function LeavingNotice() {
  const [leaving, setLeaving] = useState<Leaving | null>(null)
  useEffect(() => {
    let alive = true
    const look = () => void api.leaving().then((now) => alive && setLeaving(now)).catch(() => {})
    look()
    const timer = window.setInterval(look, 500)
    return () => {
      alive = false
      window.clearInterval(timer)
    }
  }, [])
  if (!leaving) return null

  const stay = async () => {
    await api.keepOn()
    setLeaving(null)
  }

  return (
    <div role="alert" className="flex shrink-0 items-center justify-between gap-4 border-b border-border bg-secondary px-6 py-3">
      <p className="text-sm">
        The PC {leaving.then === 'hibernate' ? 'hibernates' : 'shuts down'} in{' '}
        <span className="font-bold tabular-nums">{leaving.seconds}</span> {leaving.seconds === 1 ? 'second' : 'seconds'}.
      </p>
      <Button onClick={() => void stay()}>Leave it on</Button>
    </div>
  )
}
