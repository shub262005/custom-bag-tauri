import React, { useMemo, useState } from 'react'
import { KeyRound, Plus, ShieldCheck, UserCheck, UserCog, UserX } from 'lucide-react'
import { PageHeader } from '../../components/layout/PageHeader'
import { Badge } from '../../components/ui/Badge'
import { Button } from '../../components/ui/Button'
import { Card } from '../../components/ui/Card'
import { ConfirmDialog } from '../../components/ui/ConfirmDialog'
import { EmptyState } from '../../components/ui/EmptyState'
import { ErrorAlert } from '../../components/ui/ErrorAlert'
import { SkeletonTable } from '../../components/ui/Skeleton'
import { StatCard } from '../../components/ui/StatCard'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '../../components/ui/Table'
import { getErrorMessage } from '../../api/errorParser'
import { useToast } from '../../context/ToastContext'
import { useAuth } from '../../hooks/useAuth'
import { formatDate } from '../../utils/formatters'
import type { UserRole } from '../../types'
import { ResetPasswordModal } from './ResetPasswordModal'
import { StaffUserFormModal } from './StaffUserFormModal'
import type { CreateStaffUserRequest, StaffUserResponse } from './userApi'
import { useStaffUsers } from './useStaffUsers'

const ROLE_LABELS: Record<UserRole, string> = {
  ADMIN: 'Administrator',
  INVENTORY_MANAGER: 'Inventory Manager',
  CASHIER: 'Cashier',
}

export const StaffUsersPage: React.FC = () => {
  const { user: currentUser } = useAuth()
  const { success, error } = useToast()
  const {
    usersQuery,
    createMutation,
    updateRoleMutation,
    updateStatusMutation,
    resetPasswordMutation,
  } = useStaffUsers()

  const [createOpen, setCreateOpen] = useState(false)
  const [passwordTarget, setPasswordTarget] = useState<StaffUserResponse | null>(null)
  const [statusTarget, setStatusTarget] = useState<StaffUserResponse | null>(null)

  const staffUsers = useMemo(() => usersQuery.data ?? [], [usersQuery.data])
  const activeAdmins = useMemo(
    () => staffUsers.filter((u) => u.role === 'ADMIN' && u.status === 'ACTIVE').length,
    [staffUsers],
  )
  const activeStaff = useMemo(
    () => staffUsers.filter((u) => u.status === 'ACTIVE').length,
    [staffUsers],
  )

  const handleCreate = async (request: CreateStaffUserRequest) => {
    await createMutation.mutateAsync(request)
    success(`Staff account created for ${request.name}`)
  }

  const handleRoleChange = async (staff: StaffUserResponse, role: UserRole) => {
    if (staff.role === role) return
    try {
      await updateRoleMutation.mutateAsync({ id: staff.id, role })
      success(`Updated role for ${staff.name} to ${ROLE_LABELS[role]}`)
    } catch (err) {
      error(getErrorMessage(err))
    }
  }

  const handleConfirmStatusChange = async () => {
    if (!statusTarget) return
    const nextStatus = statusTarget.status === 'ACTIVE' ? 'INACTIVE' : 'ACTIVE'
    try {
      await updateStatusMutation.mutateAsync({ id: statusTarget.id, status: nextStatus })
      success(`${statusTarget.name} is now ${nextStatus === 'ACTIVE' ? 'active' : 'inactive'}`)
      setStatusTarget(null)
    } catch (err) {
      error(getErrorMessage(err))
    }
  }

  const handleResetPassword = async (id: number, newPassword: string) => {
    await resetPasswordMutation.mutateAsync({ id, newPassword })
    success('Staff password updated successfully')
  }

  const isLastActiveAdmin = (staff: StaffUserResponse) =>
    staff.role === 'ADMIN' && staff.status === 'ACTIVE' && activeAdmins <= 1

  return (
    <div className="space-y-6">
      <PageHeader
        title="Staff Accounts"
        description="Create and manage administrator, inventory manager, and cashier accounts."
        breadcrumbs={[{ label: 'Dashboard', href: '/dashboard' }, { label: 'Staff Accounts' }]}
        actions={
          <Button leftIcon={<Plus className="h-4 w-4" />} onClick={() => setCreateOpen(true)}>
            Add Staff Account
          </Button>
        }
      />

      <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
        <StatCard
          title="Total Staff"
          value={staffUsers.length}
          subtitle="Registered staff logins"
          icon={<UserCog className="h-5 w-5 text-brand-700" />}
        />
        <StatCard
          title="Active Accounts"
          value={activeStaff}
          subtitle="Currently enabled to sign in"
          icon={<UserCheck className="h-5 w-5 text-emerald-700" />}
        />
        <StatCard
          title="Active Administrators"
          value={activeAdmins}
          subtitle="At least one active admin required"
          icon={<ShieldCheck className="h-5 w-5 text-accent-700" />}
        />
      </div>

      <Card className="overflow-hidden">
        {usersQuery.isPending ? (
          <div className="p-4">
            <SkeletonTable rows={4} cols={6} />
          </div>
        ) : usersQuery.isError ? (
          <div className="p-5">
            <ErrorAlert
              message={getErrorMessage(usersQuery.error)}
              onRetry={() => {
                void usersQuery.refetch()
              }}
            />
          </div>
        ) : !staffUsers.length ? (
          <div className="p-8">
            <EmptyState
              title="No staff accounts found"
              description="Create a staff account to grant store access."
              action={
                <Button leftIcon={<Plus className="h-4 w-4" />} onClick={() => setCreateOpen(true)}>
                  Add Staff Account
                </Button>
              }
            />
          </div>
        ) : (
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Name</TableHead>
                <TableHead>Email</TableHead>
                <TableHead>Role</TableHead>
                <TableHead>Status</TableHead>
                <TableHead>Created</TableHead>
                <TableHead className="text-right">Actions</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {staffUsers.map((staff) => {
                const isSelf = currentUser?.id === staff.id
                const lastAdmin = isLastActiveAdmin(staff)
                const cannotDeactivate = staff.status === 'ACTIVE' && (isSelf || lastAdmin)

                return (
                  <TableRow key={staff.id}>
                    <TableCell>
                      <div className="flex items-center gap-2">
                        <span className="font-medium text-slate-900">{staff.name}</span>
                        {isSelf && <Badge variant="info" size="sm">You</Badge>}
                      </div>
                    </TableCell>
                    <TableCell className="text-slate-600">{staff.email}</TableCell>
                    <TableCell>
                      <select
                        aria-label={`Role for ${staff.name}`}
                        value={staff.role}
                        disabled={lastAdmin || updateRoleMutation.isPending}
                        onChange={(e) => {
                          void handleRoleChange(staff, e.target.value as UserRole)
                        }}
                        title={
                          lastAdmin
                            ? 'At least one active administrator is required'
                            : 'Change staff role'
                        }
                        className="rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-800 focus:border-brand-500 focus:outline-none focus:ring-1 focus:ring-brand-500 disabled:bg-slate-100 disabled:text-slate-500"
                      >
                        <option value="ADMIN">Administrator</option>
                        <option value="INVENTORY_MANAGER">Inventory Manager</option>
                        <option value="CASHIER">Cashier</option>
                      </select>
                    </TableCell>
                    <TableCell>
                      <Badge variant={staff.status === 'ACTIVE' ? 'success' : 'neutral'} dot>
                        {staff.status === 'ACTIVE' ? 'Active' : 'Inactive'}
                      </Badge>
                    </TableCell>
                    <TableCell className="text-xs text-slate-500">
                      {formatDate(staff.createdAt.slice(0, 10))}
                    </TableCell>
                    <TableCell className="text-right">
                      <div className="inline-flex items-center justify-end gap-2">
                        <Button
                          size="sm"
                          variant="secondary"
                          leftIcon={<KeyRound className="h-3.5 w-3.5" />}
                          onClick={() => setPasswordTarget(staff)}
                        >
                          Reset Password
                        </Button>
                        <Button
                          size="sm"
                          variant={staff.status === 'ACTIVE' ? 'ghost' : 'secondary'}
                          disabled={cannotDeactivate}
                          title={
                            isSelf
                              ? 'You cannot deactivate your own account'
                              : lastAdmin
                              ? 'Cannot deactivate the last active administrator'
                              : undefined
                          }
                          leftIcon={
                            staff.status === 'ACTIVE' ? (
                              <UserX className="h-3.5 w-3.5 text-rose-600" />
                            ) : (
                              <UserCheck className="h-3.5 w-3.5 text-emerald-600" />
                            )
                          }
                          onClick={() => setStatusTarget(staff)}
                        >
                          {staff.status === 'ACTIVE' ? 'Deactivate' : 'Activate'}
                        </Button>
                      </div>
                    </TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
        )}
      </Card>

      <StaffUserFormModal
        isOpen={createOpen}
        onClose={() => setCreateOpen(false)}
        onSubmit={handleCreate}
        isSubmitting={createMutation.isPending}
      />

      <ResetPasswordModal
        target={passwordTarget}
        onClose={() => setPasswordTarget(null)}
        onSubmit={handleResetPassword}
        isSubmitting={resetPasswordMutation.isPending}
      />

      <ConfirmDialog
        isOpen={Boolean(statusTarget)}
        title={
          statusTarget?.status === 'ACTIVE' ? 'Deactivate Staff Account' : 'Activate Staff Account'
        }
        message={
          statusTarget?.status === 'ACTIVE'
            ? `Deactivate ${statusTarget.name} (${statusTarget.email})? They will no longer be able to sign in.`
            : `Re-enable sign in access for ${statusTarget?.name} (${statusTarget?.email})?`
        }
        confirmLabel={statusTarget?.status === 'ACTIVE' ? 'Deactivate' : 'Activate'}
        isDestructive={statusTarget?.status === 'ACTIVE'}
        isLoading={updateStatusMutation.isPending}
        onConfirm={() => {
          void handleConfirmStatusChange()
        }}
        onCancel={() => setStatusTarget(null)}
      />
    </div>
  )
}
