import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import '@fontsource/plus-jakarta-sans/400.css'
import '@fontsource/plus-jakarta-sans/500.css'
import '@fontsource/plus-jakarta-sans/600.css'
import '@fontsource/plus-jakarta-sans/700.css'
import '@fontsource/plus-jakarta-sans/800.css'
import '@fontsource/playfair-display/500.css'
import '@fontsource/playfair-display/600.css'
import '@fontsource/playfair-display/700.css'
import '@fontsource/playfair-display/500-italic.css'
import '@fontsource/playfair-display/600-italic.css'
import './index.css'
import App from './App.tsx'
import { ToastProvider } from './context/ToastContext.tsx'
import { AuthProvider } from './context/AuthContext.tsx'
import { DesktopStartupGate } from './components/common/DesktopStartupGate.tsx'

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      // Retry twice with exponential back-off (1 s → 2 s) before showing an error.
      // Helps survive brief network hiccups or a slow backend restart.
      retry: 2,
      retryDelay: (attempt) => Math.min(1000 * 2 ** attempt, 8000),
      // Re-fetch when the user returns to the browser tab.
      // This is the main fix: if the backend restarted while you were away,
      // the queries heal automatically instead of staying stuck in error state.
      refetchOnWindowFocus: true,
      // Keep data "fresh" for 30 seconds; after that it will silently re-fetch
      // in the background when the component is visible.
      staleTime: 1000 * 30,
    },
  },
})

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <DesktopStartupGate>
        <ToastProvider>
          <AuthProvider>
            <App />
          </AuthProvider>
        </ToastProvider>
      </DesktopStartupGate>
    </QueryClientProvider>
  </StrictMode>,
)
