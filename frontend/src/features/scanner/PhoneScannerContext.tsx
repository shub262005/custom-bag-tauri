import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { axiosClient } from '../../api/axiosClient'
import { ScannerContext, type ScannerContextValue, type ScannerTarget } from './phoneScannerState'

export function PhoneScannerProvider({ children }: { children: ReactNode }) {
  const active = useRef<(() => ScannerTarget) | null>(null)
  const [lanScannerEnabled, setLanScannerEnabled] = useState(
    () => import.meta.env.VITE_LAN_PHONE_SCANNER_ENABLED === 'true',
  )
  const [target, setTarget] = useState<ScannerContextValue['target']>(null)
  const [expanded, setExpanded] = useState(false)
  const [phoneConnected, setPhoneConnected] = useState(false)

  useEffect(() => {
    let activeMount = true
    axiosClient
      .get<{ lanPhoneScannerEnabled?: boolean }>('/health')
      .then(({ data }) => {
        if (activeMount && typeof data?.lanPhoneScannerEnabled === 'boolean') {
          setLanScannerEnabled(data.lanPhoneScannerEnabled)
        }
      })
      .catch(() => {})
    return () => {
      activeMount = false
    }
  }, [])

  const getTarget = useCallback(() => active.current?.() ?? null, [])
  const refresh = useCallback(() => {
    const current = active.current?.()
    setTarget(prev => {
      if (!current) return prev === null ? prev : null
      if (prev?.id === current.id && prev.label === current.label && prev.disabled === current.disabled) return prev
      return { id: current.id, label: current.label, disabled: current.disabled }
    })
  }, [])
  const register = useCallback((get: () => ScannerTarget) => {
    active.current = get; refresh()
    return () => { if (active.current === get) { active.current = null; refresh() } }
  }, [refresh])
  const show = useCallback(() => setExpanded(true), [])
  const hide = useCallback(() => setExpanded(false), [])
  const value = useMemo(
    () => ({ lanScannerEnabled, target, getTarget, refresh, register, expanded, show, hide, phoneConnected, setPhoneConnected }),
    [lanScannerEnabled, target, getTarget, refresh, register, expanded, show, hide, phoneConnected],
  )
  return <ScannerContext.Provider value={value}>{children}</ScannerContext.Provider>
}

