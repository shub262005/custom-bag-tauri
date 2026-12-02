import axios, { AxiosError, type InternalAxiosRequestConfig } from 'axios'
import { AUTH_UNAUTHORIZED_EVENT, getStoredToken } from '../auth/authStorage'
import { getApiBaseUrlSync, resolveApiBaseUrl } from './apiConfig'

/**
 * Shared Axios client for the Inventory Management System.
 *
 * - Uses '/api/v1' (Vite proxy) in browser dev mode and resolves the dynamic
 *   loopback URL from Tauri IPC when packaged as a desktop application.
 * - Attaches the persisted Spring Security JWT when one is available.
 */
export const axiosClient = axios.create({
  baseURL: getApiBaseUrlSync(),
  // Axios selects JSON for object bodies; the browser supplies the boundary for FormData.
  timeout: 15000,
})

axiosClient.interceptors.request.use(
  async (config: InternalAxiosRequestConfig) => {
    const resolvedBaseUrl = await resolveApiBaseUrl()
    config.baseURL = resolvedBaseUrl
    axiosClient.defaults.baseURL = resolvedBaseUrl

    const token = getStoredToken()
    if (token) {
      config.headers.Authorization = `Bearer ${token}`
    }
    return config
  },
  (error: AxiosError) => {
    return Promise.reject(error)
  }
)

// Response interceptor for consistent error propagation
axiosClient.interceptors.response.use(
  (response) => response,
  (error: AxiosError) => {
    if (error.response?.status === 401 && getStoredToken()) {
      window.dispatchEvent(new Event(AUTH_UNAUTHORIZED_EVENT))
    }
    return Promise.reject(error)
  }
)

export default axiosClient
