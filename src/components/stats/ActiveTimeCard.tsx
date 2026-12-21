import { ClockCircleOutlined, CaretUpOutlined, CaretDownOutlined, MinusOutlined } from '@ant-design/icons'
import { formatActiveTime } from '../../lib/stats'
import { t } from '../../lib/i18n'

interface Props {
  todaySeconds: number
  avgSeconds: number
  trend: 'up' | 'down' | 'flat'
  onClick?: () => void
}

export default function ActiveTimeCard({ todaySeconds, avgSeconds, trend, onClick }: Props) {
  const TrendIcon = trend === 'up' ? CaretUpOutlined : trend === 'down' ? CaretDownOutlined : MinusOutlined
  const trendColor = trend === 'up' ? 'text-green-500' : trend === 'down' ? 'text-red-500' : 'text-gray-400'

  return (
    <button type="button" onClick={onClick} className="bg-white rounded-xl p-4 shadow-sm text-left w-full active:scale-[.985] transition-transform">
      <div className="inline-flex items-center justify-center w-9 h-9 rounded-lg bg-blue-50 text-blue-500 text-lg mb-2">
        <ClockCircleOutlined />
      </div>
      <div className="flex items-baseline gap-1">
        <span className="text-3xl font-bold">{formatActiveTime(todaySeconds)}</span>
        <span className="text-xs text-gray-400">{t('stats.today')}</span>
      </div>
      <div className="flex items-center gap-1 mt-1">
        <span className="text-xs text-gray-400">
          {t('stats.avgPerDay', { time: formatActiveTime(avgSeconds) })}
        </span>
        <span className={`text-xs ${trendColor}`}>
          <TrendIcon />
        </span>
      </div>
    </button>
  )
}
