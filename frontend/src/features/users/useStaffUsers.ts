import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { userApi, type CreateStaffUserRequest, type UserStatus } from './userApi'
import type { UserRole } from '../../types'

export const STAFF_USERS_KEY = ['staff-users'] as const

export function useStaffUsers() {
  const queryClient = useQueryClient()

  const usersQuery = useQuery({
    queryKey: STAFF_USERS_KEY,
    queryFn: userApi.listUsers,
  })

  const createMutation = useMutation({
    mutationFn: (request: CreateStaffUserRequest) => userApi.createUser(request),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: STAFF_USERS_KEY }),
  })

  const updateRoleMutation = useMutation({
    mutationFn: ({ id, role }: { id: number; role: UserRole }) => userApi.updateRole(id, role),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: STAFF_USERS_KEY }),
  })

  const updateStatusMutation = useMutation({
    mutationFn: ({ id, status }: { id: number; status: UserStatus }) => userApi.updateStatus(id, status),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: STAFF_USERS_KEY }),
  })

  const resetPasswordMutation = useMutation({
    mutationFn: ({ id, newPassword }: { id: number; newPassword: string }) =>
      userApi.resetPassword(id, newPassword),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: STAFF_USERS_KEY }),
  })

  return {
    usersQuery,
    createMutation,
    updateRoleMutation,
    updateStatusMutation,
    resetPasswordMutation,
  }
}
