import React from 'react'
import { openExternalUrl } from '../../api/apiConfig'
import { useToast } from '../../context/ToastContext'
import { useOnlineStatus } from '../../hooks/useOnlineStatus'

interface ExternalLinkProps {
  href: string
  className?: string
  title?: string
  offlineMessage?: string
  children: React.ReactNode
}

export const ExternalLink: React.FC<ExternalLinkProps> = ({
  href,
  className,
  title,
  offlineMessage = 'Internet connection required to open Google Maps.',
  children,
}) => {
  const online = useOnlineStatus()
  const { info, error } = useToast()

  const handleClick = async (event: React.MouseEvent<HTMLAnchorElement>) => {
    event.preventDefault()
    if (!online) {
      info(offlineMessage)
      return
    }
    const result = await openExternalUrl(href)
    if (!result.opened) {
      error(result.error || offlineMessage)
    }
  }

  return (
    <a
      href={href}
      target="_blank"
      rel="noreferrer"
      onClick={(event) => { void handleClick(event) }}
      aria-disabled={!online}
      className={className}
      title={!online ? `${title ? `${title} · ` : ''}Offline` : title}
    >
      {children}
    </a>
  )
}
