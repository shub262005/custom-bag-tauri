import React, { useState } from 'react'
import { Modal } from '../../components/ui/Modal'
import { Button } from '../../components/ui/Button'
import { Input } from '../../components/ui/Input'
import { Select } from '../../components/ui/Select'
import { ErrorAlert } from '../../components/ui/ErrorAlert'
import { getErrorMessage, getValidationErrors } from '../../api/errorParser'
import type { UserRole } from '../../types'
import type { CreateStaffUserRequest } from './userApi'

interface Props {
  isOpen: boolean
  onClose: () => void
  onSubmit: (request: CreateStaffUserRequest) => Promise<unknown>
  isSubmitting: boolean
}

const ROLE_OPTIONS: { value: UserRole; label: string }[] = [
  { value: 'CASHIER', label: 'Cashier (POS & Sales)' },
  { value: 'INVENTORY_MANAGER', label: 'Inventory Manager (Stock, Purchases & Reports)' },
  { value: 'ADMIN', label: 'Administrator (Full Access & Staff Management)' },
]

const StaffUserFormBody: React.FC<Omit<Props, 'isOpen'>> = ({
  onClose,
  onSubmit,
  isSubmitting,
}) => {
  const [name, setName] = useState('')
  const [email, setEmail] = useState('')
  const [role, setRole] = useState<UserRole>('CASHIER')
  const [password, setPassword] = useState('')
  const [confirmPassword, setConfirmPassword] = useState('')
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({})
  const [submitError, setSubmitError] = useState<string | null>(null)

  const validate = (): boolean => {
    const errors: Record<string, string> = {}
    if (!name.trim()) errors.name = 'Name is required'
    if (!email.trim()) errors.email = 'Email is required'
    else if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim())) errors.email = 'Enter a valid email address'
    if (password.length < 8) errors.password = 'Password must be at least 8 characters'
    else if (new TextEncoder().encode(password).length > 72) errors.password = 'Password must not exceed 72 UTF-8 bytes'
    if (password !== confirmPassword) errors.confirmPassword = 'Passwords do not match'
    setFieldErrors(errors)
    return Object.keys(errors).length === 0
  }

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault()
    setSubmitError(null)
    if (!validate()) return

    try {
      await onSubmit({
        name: name.trim(),
        email: email.trim(),
        password,
        role,
      })
      onClose()
    } catch (err) {
      const backendErrors = getValidationErrors(err)
      if (backendErrors) setFieldErrors((prev) => ({ ...prev, ...backendErrors }))
      setSubmitError(getErrorMessage(err))
    }
  }

  return (
    <form id="create-staff-user-form" onSubmit={handleSubmit} className="space-y-4" noValidate>
      {submitError && <ErrorAlert message={submitError} />}
      <Input
        label="Full Name"
        required
        value={name}
        onChange={(e) => {
          setName(e.target.value)
          if (fieldErrors.name) setFieldErrors((prev) => ({ ...prev, name: '' }))
        }}
        error={fieldErrors.name}
        disabled={isSubmitting}
      />
      <Input
        label="Email"
        type="email"
        required
        value={email}
        onChange={(e) => {
          setEmail(e.target.value)
          if (fieldErrors.email) setFieldErrors((prev) => ({ ...prev, email: '' }))
        }}
        error={fieldErrors.email}
        disabled={isSubmitting}
      />
      <Select
        label="Role"
        required
        value={role}
        onChange={(e) => setRole(e.target.value as UserRole)}
        options={ROLE_OPTIONS}
        disabled={isSubmitting}
      />
      <Input
        label="Password"
        type="password"
        required
        value={password}
        onChange={(e) => {
          setPassword(e.target.value)
          if (fieldErrors.password) setFieldErrors((prev) => ({ ...prev, password: '' }))
        }}
        error={fieldErrors.password}
        helperText="Minimum 8 characters."
        disabled={isSubmitting}
      />
      <Input
        label="Confirm Password"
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

export const StaffUserFormModal: React.FC<Props> = ({
  isOpen,
  onClose,
  onSubmit,
  isSubmitting,
}) => (
  <Modal
    isOpen={isOpen}
    onClose={onClose}
    title="Create Staff Account"
    description="Add a new staff login with role-based access."
    footer={
      <>
        <Button variant="secondary" onClick={onClose} disabled={isSubmitting}>
          Cancel
        </Button>
        <Button type="submit" form="create-staff-user-form" isLoading={isSubmitting}>
          Create Staff Account
        </Button>
      </>
    }
  >
    {isOpen && (
      <StaffUserFormBody onClose={onClose} onSubmit={onSubmit} isSubmitting={isSubmitting} />
    )}
  </Modal>
)
