import React, { useEffect, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { KeyRound, LockKeyhole, Mail, ShieldCheck, UserRound } from 'lucide-react'
import { AuthPageLayout } from '../components/auth/AuthPageLayout'
import { Button } from '../components/ui/Button'
import { Input } from '../components/ui/Input'
import { ErrorAlert } from '../components/ui/ErrorAlert'
import { getErrorMessage, getValidationErrors } from '../api/errorParser'
import { getSetupTokenFromHost } from '../api/apiConfig'
import { setupApi } from '../api/setupApi'
import { useAuth } from '../hooks/useAuth'

interface SetupForm {
  name: string
  email: string
  password: string
  confirmPassword: string
  setupToken: string
}

export const InitialSetupPage: React.FC = () => {
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const { user, isLoading: authLoading, establishSession } = useAuth()
  const [hostToken, setHostToken] = useState<string | null>(null)
  const [tokenChecked, setTokenChecked] = useState(false)
  const [form, setForm] = useState<SetupForm>({
    name: '',
    email: '',
    password: '',
    confirmPassword: '',
    setupToken: '',
  })
  const [errors, setErrors] = useState<Partial<Record<keyof SetupForm, string>>>({})
  const [requestError, setRequestError] = useState<string | null>(null)
  const [submitting, setSubmitting] = useState(false)

  const statusQuery = useQuery({
    queryKey: ['setup', 'status'],
    queryFn: setupApi.getStatus,
    retry: 2,
  })

  useEffect(() => {
    let mounted = true
    void getSetupTokenFromHost().then((token) => {
      if (mounted) {
        setHostToken(token)
        setTokenChecked(true)
      }
    })
    return () => {
      mounted = false
    }
  }, [])

  useEffect(() => {
    if (!authLoading && user) {
      navigate('/dashboard', { replace: true })
      return
    }
    if (statusQuery.data?.initialized) {
      navigate('/login', { replace: true })
    }
  }, [authLoading, user, statusQuery.data, navigate])

  const effectiveToken = hostToken || form.setupToken.trim()

  const setField = (field: keyof SetupForm, value: string) => {
    setForm((current) => ({ ...current, [field]: value }))
    setErrors((current) => ({ ...current, [field]: undefined }))
  }

  const validate = (): boolean => {
    const next: Partial<Record<keyof SetupForm, string>> = {}
    if (!form.name.trim()) next.name = 'Administrator name is required'
    if (!form.email.trim()) next.email = 'Email is required'
    else if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(form.email.trim())) next.email = 'Enter a valid email address'
    if (form.password.length < 8) next.password = 'Password must be at least 8 characters'
    else if (new TextEncoder().encode(form.password).length > 72) next.password = 'Password must not exceed 72 UTF-8 bytes'
    if (form.password !== form.confirmPassword) next.confirmPassword = 'Passwords do not match'
    if (!effectiveToken) next.setupToken = 'One-time setup token is required'
    setErrors(next)
    return Object.keys(next).length === 0
  }

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault()
    setRequestError(null)
    if (!validate()) return

    setSubmitting(true)
    try {
      const auth = await setupApi.createInitialAdmin(
        {
          name: form.name.trim(),
          email: form.email.trim(),
          password: form.password,
        },
        effectiveToken,
      )
      establishSession(auth)
      await queryClient.invalidateQueries({ queryKey: ['setup', 'status'] })
      navigate('/dashboard', { replace: true })
    } catch (err) {
      const backendErrors = getValidationErrors(err)
      if (backendErrors) setErrors((current) => ({ ...current, ...backendErrors }))
      setRequestError(getErrorMessage(err))
    } finally {
      setSubmitting(false)
    }
  }

  return (
    <AuthPageLayout
      title="Initial Administrator Setup"
      description="Create the first store administrator account to secure this installation."
      footerText="Looking for the store overview?"
      footerLinkText="View storefront"
      footerLinkTo="/home"
    >
      {statusQuery.isError && (
        <div className="mb-4">
          <ErrorAlert
            title="Cannot reach backend"
            message={getErrorMessage(statusQuery.error)}
            onRetry={() => { void statusQuery.refetch() }}
          />
        </div>
      )}

      {statusQuery.data && !statusQuery.data.initialized && !statusQuery.data.setupAvailable && (
        <div className="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-3 text-xs leading-5 text-amber-900">
          Setup token is not configured on the backend (`APP_SETUP_TOKEN`). Start via the desktop app or configure a local setup token.
        </div>
      )}

      {requestError && (
        <div className="mb-4">
          <ErrorAlert title="Setup failed" message={requestError} />
        </div>
      )}

      <div className="mb-5 flex items-start gap-2.5 rounded-lg border border-brand-200/80 bg-brand-50/70 p-3 text-xs text-brand-900">
        <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-brand-700" />
        <span>
          This one-time setup runs only before the first user is created. You can add Cashiers and Inventory Managers later under Staff Accounts.
        </span>
      </div>

      <form onSubmit={handleSubmit} className="space-y-4" noValidate>
        <Input
          label="Administrator Name"
          autoComplete="name"
          value={form.name}
          onChange={(e) => setField('name', e.target.value)}
          error={errors.name}
          leftIcon={<UserRound className="h-4 w-4" />}
          required
        />
        <Input
          label="Email"
          type="email"
          autoComplete="email"
          value={form.email}
          onChange={(e) => setField('email', e.target.value)}
          error={errors.email}
          leftIcon={<Mail className="h-4 w-4" />}
          required
        />
        <Input
          label="Password"
          type="password"
          autoComplete="new-password"
          value={form.password}
          onChange={(e) => setField('password', e.target.value)}
          error={errors.password}
          helperText="Minimum 8 characters."
          leftIcon={<LockKeyhole className="h-4 w-4" />}
          required
        />
        <Input
          label="Confirm Password"
          type="password"
          autoComplete="new-password"
          value={form.confirmPassword}
          onChange={(e) => setField('confirmPassword', e.target.value)}
          error={errors.confirmPassword}
          leftIcon={<LockKeyhole className="h-4 w-4" />}
          required
        />

        {tokenChecked && !hostToken && (
          <Input
            label="One-Time Setup Token"
            type="password"
            value={form.setupToken}
            onChange={(e) => setField('setupToken', e.target.value)}
            error={errors.setupToken}
            helperText="Provided automatically inside the desktop application."
            leftIcon={<KeyRound className="h-4 w-4" />}
            required
          />
        )}

        <Button
          type="submit"
          className="w-full"
          isLoading={submitting}
          disabled={statusQuery.isPending || !tokenChecked}
        >
          Create Administrator &amp; Continue
        </Button>
      </form>
    </AuthPageLayout>
  )
}
