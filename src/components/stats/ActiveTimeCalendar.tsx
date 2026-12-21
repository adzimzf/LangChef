import { useEffect, useState } from 'react'
import { createPortal } from 'react-dom'
import { invoke } from '@tauri-apps/api/core'
import { CloseOutlined, LeftOutlined, RightOutlined } from '@ant-design/icons'
import { type ActiveTimeRow, localDateKey, todayKey, formatActiveTime } from '../../lib/stats'
import { formatDate, t } from '../../lib/i18n'
import { useBackHandler } from '../../lib/backNav'

type View = 'month' | 'week'

/** Monday-first start of the week containing `d`. */
function weekStart(d: Date): Date {
  const out = new Date(d.getFullYear(), d.getMonth(), d.getDate())
  out.setDate(out.getDate() - ((out.getDay() + 6) % 7))
  return out
}

function addDays(d: Date, n: number): Date {
  const out = new Date(d)
  out.setDate(out.getDate() + n)
  return out
}

/** Sheet with the time spent per day, as a month or a week calendar. */
export default function ActiveTimeCalendar({ onClose }: { onClose: () => void }) {
  useBackHandler(true, onClose)
  const [view, setView] = useState<View>('month')
  const [anchor, setAnchor] = useState(() => new Date())
  const [seconds, setSeconds] = useState<Record<string, number>>({})

  // First and last day shown (month view pads to whole weeks).
  const first = view === 'month'
    ? weekStart(new Date(anchor.getFullYear(), anchor.getMonth(), 1))
    : weekStart(anchor)
  const last = view === 'month'
    ? addDays(weekStart(new Date(anchor.getFullYear(), anchor.getMonth() + 1, 0)), 6)
    : addDays(first, 6)
  const fromKey = localDateKey(first)
  const toKey = localDateKey(last)

  useEffect(() => {
    invoke<ActiveTimeRow[]>('db_get_active_time', { dateFrom: fromKey, dateTo: toKey })
      .then((rows) => setSeconds(Object.fromEntries(rows.map((r) => [r.date, r.total_seconds]))))
      .catch(() => setSeconds({}))
  }, [fromKey, toKey])

  const days: Date[] = []
  for (let d = first; d <= last; d = addDays(d, 1)) days.push(d)
  const inRange = days.filter((d) => view === 'week' || d.getMonth() === anchor.getMonth())
  const total = inRange.reduce((s, d) => s + (seconds[localDateKey(d)] ?? 0), 0)
  const today = todayKey()

  function step(dir: number) {
    setAnchor(view === 'month'
      ? new Date(anchor.getFullYear(), anchor.getMonth() + dir, 1)
      : addDays(anchor, 7 * dir))
  }

  const title = view === 'month'
    ? formatDate(anchor, { month: 'long', year: 'numeric' })
    : `${formatDate(first, { day: 'numeric', month: 'short' })} – ${formatDate(last, { day: 'numeric', month: 'short' })}`

  // In a portal above the bottom tab bar (z-50), which would otherwise cover the sheet's lower part.
  return createPortal(
    <div className="anim-backdrop fixed inset-0 z-[60] flex items-end justify-center bg-black/40" onClick={onClose}>
      <div
        role="dialog"
        aria-label={t('stats.timeCalendar')}
        className="anim-sheet w-full max-w-lg bg-white rounded-t-2xl p-5 space-y-3 safe-bottom max-h-[90vh] overflow-y-auto"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between">
          <h3 className="font-semibold">{t('stats.timeCalendar')}</h3>
          <button onClick={onClose} aria-label={t('common.close')} className="text-gray-400 p-1"><CloseOutlined /></button>
        </div>

        <div className="flex rounded-lg bg-gray-100 p-0.5 text-sm">
          {(['month', 'week'] as View[]).map((v) => (
            <button
              key={v}
              onClick={() => setView(v)}
              className={`flex-1 py-1 rounded-md ${view === v ? 'bg-white shadow-sm font-medium' : 'text-gray-500'}`}
            >
              {t(v === 'month' ? 'stats.viewMonth' : 'stats.viewWeek')}
            </button>
          ))}
        </div>

        <div className="flex items-center justify-between">
          <button onClick={() => step(-1)} className="p-2 text-gray-500" aria-label={t('common.previous')}><LeftOutlined /></button>
          <div className="text-center">
            <div className="font-medium">{title}</div>
            <div className="text-xs text-gray-400">{t('stats.timeTotal', { time: formatActiveTime(total) })}</div>
          </div>
          <button onClick={() => step(1)} className="p-2 text-gray-500" aria-label={t('common.next')}><RightOutlined /></button>
        </div>

        <div className="grid grid-cols-7 gap-1 text-center text-[11px] text-gray-400">
          {days.slice(0, 7).map((d) => (
            <div key={d.getDay()}>{formatDate(d, { weekday: 'short' })}</div>
          ))}
        </div>
        <div className="grid grid-cols-7 gap-1">
          {days.map((d) => {
            const key = localDateKey(d)
            const secs = seconds[key] ?? 0
            const outside = view === 'month' && d.getMonth() !== anchor.getMonth()
            return (
              <div
                key={key}
                className={`rounded-lg flex flex-col items-center justify-center ${view === 'week' ? 'h-20' : 'h-12'} ${
                  outside ? 'opacity-25' : ''
                } ${secs > 0 ? 'bg-blue-50' : 'bg-gray-50'} ${key === today ? 'ring-2 ring-blue-400' : ''}`}
              >
                <span className="text-xs text-gray-500">{d.getDate()}</span>
                <span className={`text-[11px] leading-tight ${secs > 0 ? 'text-blue-600 font-medium' : 'text-gray-300'}`}>
                  {secs > 0 ? formatActiveTime(secs) : '–'}
                </span>
              </div>
            )
          })}
        </div>
      </div>
    </div>,
    document.body,
  )
}
