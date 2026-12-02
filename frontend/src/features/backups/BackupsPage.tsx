import React, { useCallback, useMemo, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import {
  Archive,
  Download,
  FolderOpen,
  HardDrive,
  Plus,
  RotateCcw,
  ShieldAlert,
  Trash2,
  Upload,
} from 'lucide-react'
import { isTauriApp } from '../../api/apiConfig'
import { getErrorMessage } from '../../api/errorParser'
import { PageHeader } from '../../components/layout/PageHeader'
import { Badge } from '../../components/ui/Badge'
import { Button } from '../../components/ui/Button'
import { Card } from '../../components/ui/Card'
import { ConfirmDialog } from '../../components/ui/ConfirmDialog'
import { EmptyState } from '../../components/ui/EmptyState'
import { ErrorAlert } from '../../components/ui/ErrorAlert'
import { Input } from '../../components/ui/Input'
import { SkeletonTable } from '../../components/ui/Skeleton'
import { StatCard } from '../../components/ui/StatCard'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '../../components/ui/Table'
import { useToast } from '../../context/ToastContext'
import { useAuth } from '../../hooks/useAuth'
import { formatDate } from '../../utils/formatters'
import { backupApi, type BackupEntry, type RestoreResult } from './backupApi'

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  const kb = bytes / 1024
  if (kb < 1024) return `${kb.toFixed(1)} KB`
  const mb = kb / 1024
  if (mb < 1024) return `${mb.toFixed(2)} MB`
  return `${(mb / 1024).toFixed(2)} GB`
}

export const BackupsPage: React.FC = () => {
  const isDesktop = isTauriApp()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const { logout } = useAuth()
  const { success, error, info } = useToast()

  const backupsQuery = useQuery({
    queryKey: ['desktop-backups'],
    queryFn: backupApi.list,
    enabled: isDesktop,
  })

  const [note, setNote] = useState('')
  const [creating, setCreating] = useState(false)
  const [restoring, setRestoring] = useState(false)
  const [deleting, setDeleting] = useState(false)
  const [restoreTarget, setRestoreTarget] = useState<BackupEntry | null>(null)
  const [deleteTarget, setDeleteTarget] = useState<BackupEntry | null>(null)

  const backupsDir = backupsQuery.data?.backupsDir ?? ''
  const backups = useMemo(() => backupsQuery.data?.backups ?? [], [backupsQuery.data])

  const totalSizeBytes = useMemo(
    () => backups.reduce((sum, entry) => sum + entry.sizeBytes, 0),
    [backups],
  )

  const latestBackup = backups[0] ?? null
  const busy = creating || restoring || deleting

  const refreshBackups = useCallback(async () => {
    await queryClient.invalidateQueries({ queryKey: ['desktop-backups'] })
  }, [queryClient])

  const handleCreateBackup = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!isDesktop || busy) return
    setCreating(true)
    try {
      const created = await backupApi.create(note)
      setNote('')
      success(`Backup saved: ${created.fileName}`)
      await refreshBackups()
    } catch (err) {
      error(getErrorMessage(err))
    } finally {
      setCreating(false)
    }
  }

  const finishRestoreSessionReset = useCallback(
    (result: RestoreResult) => {
      queryClient.clear()
      logout()
      success(
        `Restored from ${result.restoredFrom}. Safety snapshot ${result.safetyBackupFile} was created first. Please sign in again.`,
      )
      navigate('/login', { replace: true })
    },
    [logout, navigate, queryClient, success],
  )

  const handleConfirmRestore = async () => {
    if (!restoreTarget || busy) return
    setRestoring(true)
    try {
      const result = await backupApi.restore(restoreTarget.fileName)
      setRestoreTarget(null)
      finishRestoreSessionReset(result)
    } catch (err) {
      error(getErrorMessage(err))
    } finally {
      setRestoring(false)
    }
  }

  const handleImportExternalBackup = async () => {
    if (!isDesktop || busy) return
    setRestoring(true)
    try {
      const result = await backupApi.pickAndRestoreExternalFile()
      if (!result) {
        return
      }
      finishRestoreSessionReset(result)
    } catch (err) {
      error(getErrorMessage(err))
    } finally {
      setRestoring(false)
    }
  }

  const handleExport = async (entry: BackupEntry) => {
    if (!isDesktop || busy) return
    try {
      const dest = await backupApi.exportCopy(entry.fileName)
      if (dest) {
        success(`Backup exported to ${dest}`)
      }
    } catch (err) {
      error(getErrorMessage(err))
    }
  }

  const handleConfirmDelete = async () => {
    if (!deleteTarget || busy) return
    setDeleting(true)
    try {
      await backupApi.remove(deleteTarget.fileName)
      info(`Deleted backup ${deleteTarget.fileName}`)
      setDeleteTarget(null)
      await refreshBackups()
    } catch (err) {
      error(getErrorMessage(err))
    } finally {
      setDeleting(false)
    }
  }

  const handleOpenFolder = async () => {
    if (!isDesktop) return
    try {
      await backupApi.openFolder()
    } catch (err) {
      error(getErrorMessage(err))
    }
  }

  if (!isDesktop) {
    return (
      <div className="space-y-6">
        <PageHeader
          title="Backup & Restore"
          description="Create full offline snapshots of your PostgreSQL inventory database and uploaded images."
        />
        <Card className="p-6">
          <div className="flex items-start gap-3">
            <ShieldAlert className="w-5 h-5 text-amber-600 shrink-0 mt-0.5" />
            <div>
              <h2 className="text-sm font-semibold text-slate-900">Desktop Application Required</h2>
              <p className="text-sm text-slate-600 mt-1">
                Offline database backup and restore is available when running Roopam Bag Mall as a Windows desktop application.
              </p>
            </div>
          </div>
        </Card>
      </div>
    )
  }

  return (
    <div className="space-y-6">
      <PageHeader
        title="Backup & Restore"
        description="Manage local offline backups of your store database and uploaded product images."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <Button
              variant="secondary"
              leftIcon={<FolderOpen className="w-4 h-4" />}
              onClick={() => void handleOpenFolder()}
              disabled={busy}
            >
              Open Folder
            </Button>
            <Button
              variant="secondary"
              leftIcon={<Upload className="w-4 h-4" />}
              onClick={() => void handleImportExternalBackup()}
              isLoading={restoring && !restoreTarget}
              disabled={busy}
            >
              Restore from File…
            </Button>
          </div>
        }
      />

      <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
        <StatCard
          title="Saved Backups"
          value={backups.length}
          subtitle="Local .zip archives"
          icon={<Archive className="w-5 h-5" />}
        />
        <StatCard
          title="Latest Snapshot"
          value={latestBackup ? formatDate(latestBackup.createdAtIso) : 'None yet'}
          subtitle={latestBackup ? latestBackup.fileName : 'Create your first backup below'}
          icon={<HardDrive className="w-5 h-5" />}
        />
        <StatCard
          title="Total Archive Size"
          value={formatBytes(totalSizeBytes)}
          subtitle={backupsDir || '%LOCALAPPDATA%\\RoopamBagMall\\backups'}
          icon={<Download className="w-5 h-5" />}
        />
      </div>

      <Card className="p-5">
        <form onSubmit={(e) => void handleCreateBackup(e)} className="flex flex-col sm:flex-row gap-3 sm:items-end">
          <div className="flex-1">
            <Input
              label="Create New Offline Backup"
              placeholder="Optional note (e.g. End of day cash close)"
              value={note}
              onChange={(e) => setNote(e.target.value)}
              disabled={busy}
            />
          </div>
          <Button
            type="submit"
            leftIcon={<Plus className="w-4 h-4" />}
            isLoading={creating}
            disabled={busy}
          >
            Create Backup Now
          </Button>
        </form>
        <p className="text-xs text-slate-500 mt-2">
          Includes a consistent PostgreSQL dump and all uploaded product photos. Stored locally in{' '}
          <span className="font-mono text-slate-700">{backupsDir || 'backups/'}</span>.
        </p>
      </Card>

      {backupsQuery.isError && (
        <ErrorAlert
          message={getErrorMessage(backupsQuery.error)}
          onRetry={() => void backupsQuery.refetch()}
        />
      )}

      <Card className="overflow-hidden">
        {backupsQuery.isLoading ? (
          <div className="p-6">
            <SkeletonTable rows={4} cols={5} />
          </div>
        ) : backups.length === 0 ? (
          <EmptyState
            icon={<Archive className="w-6 h-6" />}
            title="No local backups found"
            description="Create a backup snapshot above before major stock imports or at the end of business days."
          />
        ) : (
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Archive File</TableHead>
                <TableHead>Created</TableHead>
                <TableHead>Note</TableHead>
                <TableHead>Uploads</TableHead>
                <TableHead>Size</TableHead>
                <TableHead className="text-right">Actions</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {backups.map((entry) => (
                <TableRow key={entry.fileName}>
                  <TableCell>
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-mono text-xs font-medium text-slate-900">
                        {entry.fileName}
                      </span>
                      {entry.isPreRestoreSnapshot && (
                        <Badge variant="warning">Pre-Restore Snapshot</Badge>
                      )}
                    </div>
                  </TableCell>
                  <TableCell className="text-xs text-slate-600">
                    {formatDate(entry.createdAtIso)}
                  </TableCell>
                  <TableCell className="text-xs text-slate-600 max-w-xs truncate">
                    {entry.note || '—'}
                  </TableCell>
                  <TableCell className="text-xs text-slate-700">
                    {entry.uploadFileCount} {entry.uploadFileCount === 1 ? 'file' : 'files'}
                  </TableCell>
                  <TableCell className="text-xs text-slate-700">
                    {formatBytes(entry.sizeBytes)}
                  </TableCell>
                  <TableCell className="text-right">
                    <div className="inline-flex items-center justify-end gap-1.5">
                      <Button
                        size="sm"
                        variant="ghost"
                        leftIcon={<Download className="w-3.5 h-3.5" />}
                        onClick={() => void handleExport(entry)}
                        disabled={busy}
                        title="Save a copy to USB drive or another folder"
                      >
                        Export
                      </Button>
                      <Button
                        size="sm"
                        variant="secondary"
                        leftIcon={<RotateCcw className="w-3.5 h-3.5" />}
                        onClick={() => setRestoreTarget(entry)}
                        disabled={busy}
                      >
                        Restore
                      </Button>
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => setDeleteTarget(entry)}
                        disabled={busy}
                        aria-label={`Delete ${entry.fileName}`}
                        title="Delete local backup"
                      >
                        <Trash2 className="w-3.5 h-3.5 text-red-600" />
                      </Button>
                    </div>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        )}
      </Card>

      <ConfirmDialog
        isOpen={restoreTarget !== null}
        title="Restore From Backup?"
        isDestructive
        isLoading={restoring}
        confirmLabel="Restore Backup"
        message={
          restoreTarget
            ? `This will replace the current database and uploaded images with '${restoreTarget.fileName}'.\n\nA safety backup of your current data will be created automatically first, the local backend will briefly restart, and you will be returned to the sign-in screen.`
            : ''
        }
        onConfirm={() => void handleConfirmRestore()}
        onCancel={() => !restoring && setRestoreTarget(null)}
      />

      <ConfirmDialog
        isOpen={deleteTarget !== null}
        title="Delete Backup Archive?"
        isDestructive
        isLoading={deleting}
        confirmLabel="Delete Archive"
        message={
          deleteTarget
            ? `Permanently delete '${deleteTarget.fileName}' from your local backups folder? This cannot be undone.`
            : ''
        }
        onConfirm={() => void handleConfirmDelete()}
        onCancel={() => !deleting && setDeleteTarget(null)}
      />
    </div>
  )
}

export default BackupsPage
