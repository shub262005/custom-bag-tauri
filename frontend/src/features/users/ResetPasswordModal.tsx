import React, { useState } from 'react'
import { Modal } from '../../components/ui/Modal'
import { Button } from '../../components/ui/Button'
import { Input } from '../../components/ui/Input'
import { ErrorAlert } from '../../components/ui/ErrorAlert'
import { getErrorMessage, getValidationErrors } from '../../api/errorParser'
import type { StaffUserResponse } from './userApi'

interface Props {
  target: StaffUserResponse | null
  onClose: () => void
  onSubmit: (id: number, newPassword: string) => Promise<unknown>
  isSubmitting: boolean
}

const ResetPasswordBody: React.FC<{
  target: StaffUserResponse
  onClose: () => void
  onSubmit: (id: number, newPassword: string) => Promise<unknown>
  isSubmitting: boolean
}> = ({ target, onClose, onSubmit, isSubmitting }) => {
  const [newPassword, setNewPassword] = useState('')
  const [confirmPassword, setConfirmPassword] = useState('')
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({})
  const [submitError, setSubmitError] = useState<string | null>(null)

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault()
    setSubmitError(null)

    const errors: Record<string, string> = {}
    if (newPassword.length < 8) errors.newPassword = 'Password must be at least 8 characters'
    else if (new TextEncoder().encode(newPassword).length > 72) errors.newPassword = 'Password must not exceed 72 UTF-8 bytes'
    if (newPassword !== confirmPassword) errors.confirmPassword = 'Passwords do not match'
    setFieldErrors(errors)
    if (Object.keys(errors).length > 0) return

    try {
      await onSubmit(target.id, newPassword)
      onClose()
    } catch (err) {
      const backendErrors = getValidationErrors(err)
      if (backendErrors) setFieldErrors((prev) => ({ ...prev, ...backendErrors }))
      setSubmitError(getErrorMessage(err))
    }
  }

  return (
    <form id="reset-staff-password-form" onSubmit={handleSubmit} className="space-y-4" noValidate>
      {submitError && <ErrorAlert message={submitError} />}
      <Input
        label="New Password"
        type="password"
        required
        value={newPassword}
        onChange={(e) => {
          setNewPassword(e.target.value)
          if (fieldErrors.newPassword) setFieldErrors((prev) => ({ ...prev, newPassword: '' }))
        }}
        error={fieldErrors.newPassword}
        helperText="Minimum 8 characters."
        disabled={isSubmitting}
      />
      <Input
        label="Confirm New Password"
        type="password"
        required
        value={confirmPassword}
        onChange={(e) => {
          setConfirmPassword(e.target.value)
          if (fieldErrors.confirmPassword) setFieldErrors((prev) => ({ ...prev, confirmPassword: '' }))
        }}
        error={fieldErrors.confirmPassword}
        disabled={isSubmitting}
      />
    </form>
  )
}

export const ResetPasswordModal: React.FC<Props> = ({
  target,
  onClose,
  onSubmit,
  isSubmitting,
}) => (
  <Modal
    isOpen={Boolean(target)}
    onClose={onClose}
    title="Reset Staff Password"
    description={target ? `Set a new password for ${target.name} (${target.email}).` : undefined}
    size="sm"
    footer={
      <>
        <Button variant="secondary" onClick={onClose} disabled={isSubmitting}>
          Cancel
        </Button>
        <Button type="submit" form="reset-staff-password-form" isLoading={isSubmitting}>
          Reset Password
        </Button>
      </>
    }
  >
    {target && (
      <ResetPasswordBody
        key={target.id}
        target={target}
        onClose={onClose}
        onSubmit={onSubmit}
        isSubmitting={isSubmitting}
      />
    )}
  </Modal>
)
