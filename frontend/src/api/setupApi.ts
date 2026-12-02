import { axiosClient } from './axiosClient'
import type { AuthResponse } from '../types'

export interface SetupStatusResponse {
  initialized: boolean
  setupAvailable: boolean
}

export interface InitialAdminSetupRequest {
  name: string
  email: string
  password: string
}

export const setupApi = {
  async getStatus(): Promise<SetupStatusResponse> {
    const response = await axiosClient.get<SetupStatusResponse>('/setup/status')
    return response.data
  },

  async createInitialAdmin(
    request: InitialAdminSetupRequest,
    setupToken: string,
  ): Promise<AuthResponse> {
    const response = await axiosClient.post<AuthResponse>('/setup/admin', request, {
      headers: {
        'X-Setup-Token': setupToken,
      },
    })
    return response.data
  },
}
