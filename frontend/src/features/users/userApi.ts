import { axiosClient } from '../../api/axiosClient'
import type { UserRole } from '../../types'

export type UserStatus = 'ACTIVE' | 'INACTIVE'

export interface StaffUserResponse {
  id: number
  name: string
  email: string
  role: UserRole
  status: UserStatus
  createdAt: string
  updatedAt: string
}

export interface CreateStaffUserRequest {
  name: string
  email: string
  password: string
  role: UserRole
}

export const userApi = {
  async listUsers(): Promise<StaffUserResponse[]> {
    const response = await axiosClient.get<StaffUserResponse[]>('/users')
    return response.data
  },

  async createUser(request: CreateStaffUserRequest): Promise<StaffUserResponse> {
    const response = await axiosClient.post<StaffUserResponse>('/users', request)
    return response.data
  },

  async updateRole(id: number, role: UserRole): Promise<StaffUserResponse> {
    const response = await axiosClient.patch<StaffUserResponse>(`/users/${id}/role`, { role })
    return response.data
  },

  async updateStatus(id: number, status: UserStatus): Promise<StaffUserResponse> {
    const response = await axiosClient.patch<StaffUserResponse>(`/users/${id}/status`, { status })
    return response.data
  },

  async resetPassword(id: number, newPassword: string): Promise<StaffUserResponse> {
    const response = await axiosClient.patch<StaffUserResponse>(`/users/${id}/password`, { newPassword })
    return response.data
  },
}
