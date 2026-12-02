let cachedApiBaseUrl = '/api/v1'
let resolutionPromise: Promise<string> | null = null

export function isTauriApp(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

export function normalizeApiBaseUrl(rawUrl: string): string {
  const trimmed = rawUrl.trim().replace(/\/+$/, '')
  if (!trimmed) return '/api/v1'
  return trimmed.endsWith('/api/v1') ? trimmed : `${trimmed}/api/v1`
}

export function getApiBaseUrlSync(): string {
  return cachedApiBaseUrl
}

export function setResolvedApiBaseUrl(rawUrl: string): string {
  const normalized = normalizeApiBaseUrl(rawUrl)
  cachedApiBaseUrl = normalized
  resolutionPromise = Promise.resolve(normalized)
  return normalized
}

export function resetApiBaseUrlCache(): void {
  resolutionPromise = null
}

export async function resolveApiBaseUrl(): Promise<string> {
  if (!isTauriApp()) {
    cachedApiBaseUrl = '/api/v1'
    return cachedApiBaseUrl
  }

  if (!resolutionPromise) {
    resolutionPromise = (async () => {
      try {
        const { invoke } = await import('@tauri-apps/api/core')
        const backendOrigin = await invoke<string>('get_backend_url')
        cachedApiBaseUrl = normalizeApiBaseUrl(backendOrigin)
        return cachedApiBaseUrl
      } catch (err) {
        resolutionPromise = null
        throw err
      }
    })()
  }

  return resolutionPromise
}

export async function apiUrl(path: string): Promise<string> {
  const base = await resolveApiBaseUrl()
  const normalizedPath = path.startsWith('/') ? path : `/${path}`
  return `${base}${normalizedPath}`
}

export async function getSetupTokenFromHost(): Promise<string | null> {
  if (!isTauriApp()) {
    return null
  }
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    const token = await invoke<string | null>('get_setup_token')
    return token?.trim() || null
  } catch {
    return null
  }
}

export interface ExternalLinkResult {
  opened: boolean
  offline?: boolean
  error?: string
}

export async function openExternalUrl(url: string): Promise<ExternalLinkResult> {
  if (!/^https?:\/\//i.test(url)) {
    return { opened: false, error: 'Unsupported external link protocol.' }
  }
  if (typeof navigator !== 'undefined' && navigator.onLine === false) {
    return {
      opened: false,
      offline: true,
      error: 'You are currently offline. Connect to the internet to open external links.',
    }
  }
  try {
    if (isTauriApp()) {
      const { openUrl } = await import('@tauri-apps/plugin-opener')
      await openUrl(url)
      return { opened: true }
    }
    const win = window.open(url, '_blank', 'noopener,noreferrer')
    if (!win) {
      return { opened: false, error: 'The external link was blocked by the browser.' }
    }
    return { opened: true }
  } catch {
    return {
      opened: false,
      error: 'Could not open external link. Check your internet connection or default browser.',
    }
  }
}
