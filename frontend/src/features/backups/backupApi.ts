import { isTauriApp, setResolvedApiBaseUrl } from '../../api/apiConfig'

export interface BackupEntry {
  fileName: string
  filePath: string
  sizeBytes: number
  createdAtIso: string
  uploadFileCount: number
  note: string | null
  isPreRestoreSnapshot: boolean
}

export interface BackupListResponse {
  backupsDir: string
  backups: BackupEntry[]
}

export interface RestoreResult {
  restoredFrom: string
  safetyBackupFile: string
  restoredUploadsCount: number
  backendUrl: string
}

function assertDesktopRuntime(): void {
  if (!isTauriApp()) {
    throw new Error('Offline backup and restore is only available inside the desktop application.')
  }
}

export const backupApi = {
  list: async (): Promise<BackupListResponse> => {
    assertDesktopRuntime()
    const { invoke } = await import('@tauri-apps/api/core')
    return invoke<BackupListResponse>('list_backups')
  },

  create: async (note?: string): Promise<BackupEntry> => {
    assertDesktopRuntime()
    const { invoke } = await import('@tauri-apps/api/core')
    return invoke<BackupEntry>('create_backup', { note: note?.trim() || null })
  },

  restore: async (fileName: string): Promise<RestoreResult> => {
    assertDesktopRuntime()
    const { invoke } = await import('@tauri-apps/api/core')
    const result = await invoke<RestoreResult>('restore_backup', { fileName })
    setResolvedApiBaseUrl(result.backendUrl)
    return result
  },

  pickAndRestoreExternalFile: async (): Promise<RestoreResult | null> => {
    assertDesktopRuntime()
    const { open } = await import('@tauri-apps/plugin-dialog')
    const selected = await open({
      title: 'Select Backup Archive (.zip)',
      multiple: false,
      directory: false,
      filters: [{ name: 'Roopam Backup Archive', extensions: ['zip'] }],
    })
    if (!selected || typeof selected !== 'string') {
      return null
    }
    const { invoke } = await import('@tauri-apps/api/core')
    const result = await invoke<RestoreResult>('restore_backup_from_path', {
      archivePath: selected,
    })
    setResolvedApiBaseUrl(result.backendUrl)
    return result
  },

  exportCopy: async (fileName: string): Promise<string | null> => {
    assertDesktopRuntime()
    const { save } = await import('@tauri-apps/plugin-dialog')
    const destination = await save({
      title: 'Export Backup Archive',
      defaultPath: fileName,
      filters: [{ name: 'ZIP Archive', extensions: ['zip'] }],
    })
    if (!destination) {
      return null
    }
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke<void>('export_backup_file', {
      fileName,
      destinationPath: destination,
    })
    return destination
  },

  remove: async (fileName: string): Promise<void> => {
    assertDesktopRuntime()
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke<void>('delete_backup', { fileName })
  },

  openFolder: async (): Promise<void> => {
    assertDesktopRuntime()
    const { invoke } = await import('@tauri-apps/api/core')
    await invoke<void>('open_backups_folder')
  },
}
