import { createContext } from 'react'
import type { AuthResponse, AuthenticatedUser, LoginRequest } from '../types'

export interface AuthContextValue {
  user: AuthenticatedUser | null
  isAuthenticated: boolean
  isLoading: boolean
  login: (request: LoginRequest) => Promise<AuthenticatedUser>
  establishSession: (authResponse: AuthResponse) => AuthenticatedUser
  logout: () => void
  refreshUser: () => Promise<AuthenticatedUser | null>
}

export const AuthContext = createContext<AuthContextValue | undefined>(undefined)
