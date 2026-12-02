import React, { useEffect, useState } from 'react'
import { useLocation, useNavigate } from 'react-router-dom'
import { useQuery } from '@tanstack/react-query'
import { LockKeyhole, Mail } from 'lucide-react'
import { AuthPageLayout } from '../components/auth/AuthPageLayout'
import { Button } from '../components/ui/Button'
import { Input } from '../components/ui/Input'
import { ErrorAlert } from '../components/ui/ErrorAlert'
import { getErrorMessage } from '../api/errorParser'
import { setupApi } from '../api/setupApi'
import { useAuth } from '../hooks/useAuth'
import type { UserRole } from '../types'

interface LoginLocationState {
  from?: { pathname?: string }
}

const loginDestination = (role: UserRole, pathname?: string) => {
  if (!pathname || pathname === '/login') return '/dashboard'
  if (role === 'CASHIER' && pathname !== '/dashboard' && pathname !== '/sales' && !pathname.startsWith('/sales/')) return '/dashboard'
  return pathname
}

export const LoginPage: React.FC = () => {
  const { login, user, isLoading } = useAuth()
  const navigate = useNavigate()
  const location = useLocation()
  const state = location.state as LoginLocationState | null
  const [email, setEmail] = useState('')
  const [password, setPassword] = useState('')
  const [error, setError] = useState<string | null>(null)
  const [submitting, setSubmitting] = useState(false)

  const setupStatus = useQuery({
    queryKey: ['setup', 'status'],
    queryFn: setupApi.getStatus,
    retry: 1,
  })

  useEffect(() => {
    if (setupStatus.data && !setupStatus.data.initialized) {
      navigate('/setup', { replace: true })
    }
  }, [setupStatus.data, navigate])

  useEffect(() => {
    if (!isLoading && user) {
      navigate(loginDestination(user.role, state?.from?.pathname), { replace: true })
    }
  }, [isLoading, user, navigate, state?.from?.pathname])

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault()
    setError(null)
    setSubmitting(true)
    try {
      const authenticatedUser = await login({ email, password })
      navigate(loginDestination(authenticatedUser.role, state?.from?.pathname), {
        replace: true,
      })
    } catch (requestError) {
      setError(getErrorMessage(requestError))
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <AuthPageLayout
      title="Sign in"
      description="Sign in to access Roopam Bag Mall inventory, billing, and store operations."
      footerText="Looking for store details?"
      footerLinkText="View storefront"
      footerLinkTo="/home"
    >
      {error && <div className="mb-4"><ErrorAlert title="Unable to sign in" message={error} /></div>}

      <form onSubmit={handleSubmit} className="space-y-4" noValidate>
        <Input
          label="Email"
          type="email"
          autoComplete="email"
          value={email}
          onChange={(event) => setEmail(event.target.value)}
          leftIcon={<Mail className="w-4 h-4" />}
          required
        />
        <Input
          label="Password"
          type="password"
          autoComplete="current-password"
          value={password}
          onChange={(event) => setPassword(event.target.value)}
          leftIcon={<LockKeyhole className="w-4 h-4" />}
          required
        />
        <Button type="submit" className="w-full" isLoading={submitting} disabled={!email || !password}>
          Sign in
        </Button>
      </form>
    </AuthPageLayout>
  )
}
