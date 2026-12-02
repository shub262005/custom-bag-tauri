import React, { useEffect, useState } from 'react'
import { AlertTriangle, FolderOpen, Loader2, RefreshCw } from 'lucide-react'
import {
  isTauriApp,
  resetApiBaseUrlCache,
  resolveApiBaseUrl,
  setResolvedApiBaseUrl,
} from '../../api/apiConfig'

interface StartupState {
  phase: 'initializing' | 'starting_database' | 'starting_backend' | 'ready' | 'error' | string
  message: string
  error: string | null
  backendUrl: string | null
}

const INITIAL_STATE: StartupState = {
  phase: 'initializing',
  message: 'Starting Roopam Store Bag Mall…',
  error: null,
  backendUrl: null,
}

export const DesktopStartupGate: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const isTauri = isTauriApp()
  const [state, setState] = useState<StartupState>(INITIAL_STATE)
  const [urlResolved, setUrlResolved] = useState(!isTauri)

  useEffect(() => {
    if (!isTauri) return
    let active = true
    let unlisten: (() => void) | undefined

    const handleState = async (next: StartupState) => {
      if (!active) return
      setState(next)
      if (next.phase === 'ready') {
        try {
          if (next.backendUrl) {
            setResolvedApiBaseUrl(next.backendUrl)
          } else {
            resetApiBaseUrlCache()
            await resolveApiBaseUrl()
          }
          if (active) setUrlResolved(true)
        } catch (err) {
          if (active) {
            setState({
              phase: 'error',
              message: 'Failed to resolve local backend address',
              error: err instanceof Error ? err.message : String(err),
              backendUrl: null,
            })
          }
        }
      }
    }

    const setup = async () => {
      const [{ invoke }, { listen }] = await Promise.all([
        import('@tauri-apps/api/core'),
        import('@tauri-apps/api/event'),
      ])

      unlisten = await listen<StartupState>('startup-state-changed', (event) => {
        void handleState(event.payload)
      })

      const current = await invoke<StartupState>('get_startup_state')
      await handleState(current)
    }

    void setup()

    return () => {
      active = false
      unlisten?.()
    }
  }, [isTauri])

  if (!isTauri || (state.phase === 'ready' && urlResolved)) {
    return <>{children}</>
  }

  const handleRetry = async () => {
    const { invoke } = await import('@tauri-apps/api/core')
    setState({ ...INITIAL_STATE, message: 'Retrying startup…' })
    await invoke('retry_startup')
  }

  const handleOpenLogs = async () => {
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke('open_logs_folder')
  }

  const isError = state.phase === 'error'

  return (
    <main className="min-h-screen bg-slate-50 flex items-center justify-center p-6">
      <div className="w-full max-w-md rounded-2xl border border-slate-200 bg-white p-8 shadow-sm text-center">
        <div className="mx-auto mb-5 flex h-16 w-16 items-center justify-center rounded-2xl border border-slate-200 bg-white p-2.5 shadow-2xs">
          <img
            src="/roopam-logo.png"
            alt="Roopam Store Bag Mall"
            className="h-full w-full object-contain"
          />
        </div>
        <h1 className="font-display text-2xl font-semibold text-slate-900">
          Roopam Store Bag Mall
        </h1>
        <p className="mt-1 text-xs font-medium text-accent-700">
          Inventory &amp; Retail POS Desktop
        </p>

        {!isError ? (
          <div className="mt-8 space-y-3" role="status" aria-live="polite">
            <Loader2 className="mx-auto h-7 w-7 animate-spin text-brand-700" />
            <p className="text-sm font-medium text-slate-700">{state.message}</p>
            <p className="text-xs text-slate-500">
              Initializing local database and backend services on 127.0.0.1…
            </p>
          </div>
        ) : (
          <div className="mt-6 space-y-4 text-left" role="alert">
            <div className="flex items-start gap-3 rounded-xl border border-rose-200 bg-rose-50 p-4 text-rose-900">
              <AlertTriangle className="mt-0.5 h-5 w-5 shrink-0 text-rose-600" />
              <div className="min-w-0">
                <p className="text-sm font-semibold">{state.message}</p>
                {state.error && (
                  <p className="mt-1.5 max-h-40 overflow-y-auto whitespace-pre-wrap break-words font-mono text-xs text-rose-800">
                    {state.error}
                  </p>
                )}
              </div>
            </div>

            <div className="flex flex-col gap-2 sm:flex-row">
              <button
                type="button"
                onClick={() => {
                  void handleRetry()
                }}
                className="inline-flex flex-1 items-center justify-center gap-2 rounded-xl bg-brand-700 px-4 py-2.5 text-sm font-semibold text-white hover:bg-brand-800 transition-colors"
              >
                <RefreshCw className="h-4 w-4" />
                <span>Retry Startup</span>
              </button>
              <button
                type="button"
                onClick={() => {
                  void handleOpenLogs()
                }}
                className="inline-flex flex-1 items-center justify-center gap-2 rounded-xl border border-slate-200 bg-white px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition-colors"
              >
                <FolderOpen className="h-4 w-4" />
                <span>Open Logs</span>
              </button>
            </div>
          </div>
        )}
      </div>
    </main>
  )
}
