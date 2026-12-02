import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
  apiUrl,
  getApiBaseUrlSync,
  isTauriApp,
  normalizeApiBaseUrl,
  openExternalUrl,
  resetApiBaseUrlCache,
  resolveApiBaseUrl,
  setResolvedApiBaseUrl,
} from '../src/api/apiConfig.ts'

test('normalizeApiBaseUrl appends /api/v1 once and strips trailing slashes', () => {
  assert.equal(normalizeApiBaseUrl('http://127.0.0.1:54321'), 'http://127.0.0.1:54321/api/v1')
  assert.equal(normalizeApiBaseUrl('http://127.0.0.1:54321/'), 'http://127.0.0.1:54321/api/v1')
  assert.equal(normalizeApiBaseUrl('http://127.0.0.1:54321/api/v1/'), 'http://127.0.0.1:54321/api/v1')
  assert.equal(normalizeApiBaseUrl('  '), '/api/v1')
})

test('browser/Vite mode resolves to relative /api/v1 proxy path', async () => {
  assert.equal(isTauriApp(), false)
  assert.equal(await resolveApiBaseUrl(), '/api/v1')
  assert.equal(getApiBaseUrlSync(), '/api/v1')
  assert.equal(await apiUrl('/health'), '/api/v1/health')
  assert.equal(await apiUrl('setup/status'), '/api/v1/setup/status')
})

test('openExternalUrl rejects non-http protocols and offline navigation gracefully', async () => {
  const invalid = await openExternalUrl('javascript:alert(1)')
  assert.equal(invalid.opened, false)

  const originalNavigator = globalThis.navigator
  Object.defineProperty(globalThis, 'navigator', {
    value: { onLine: false },
    configurable: true,
  })
  try {
    const offline = await openExternalUrl('https://www.google.com/maps')
    assert.equal(offline.opened, false)
    assert.equal(offline.offline, true)
    assert.match(offline.error, /offline/i)
  } finally {
    Object.defineProperty(globalThis, 'navigator', {
      value: originalNavigator,
      configurable: true,
    })
  }
})

test('resolveApiBaseUrl clears rejected promise cache so subsequent calls recover', async () => {
  const originalWindow = globalThis.window
  let calls = 0
  Object.defineProperty(globalThis, 'window', {
    value: {
      __TAURI_INTERNALS__: {
        invoke: async (cmd) => {
          assert.equal(cmd, 'get_backend_url')
          calls += 1
          if (calls === 1) {
            throw new Error('Backend service is not ready yet.')
          }
          return 'http://127.0.0.1:64004'
        },
      },
    },
    configurable: true,
  })
  resetApiBaseUrlCache()

  try {
    await assert.rejects(() => resolveApiBaseUrl(), /not ready/)
    const resolved = await resolveApiBaseUrl()
    assert.equal(resolved, 'http://127.0.0.1:64004/api/v1')
    assert.equal(getApiBaseUrlSync(), 'http://127.0.0.1:64004/api/v1')

    setResolvedApiBaseUrl('http://127.0.0.1:64005')
    assert.equal(getApiBaseUrlSync(), 'http://127.0.0.1:64005/api/v1')
  } finally {
    resetApiBaseUrlCache()
    Object.defineProperty(globalThis, 'window', {
      value: originalWindow,
      configurable: true,
    })
  }
})
