import { Channel } from '@tauri-apps/api/core'
import { commands, type AppError } from '../bindings'

/** I comandi Tauri tipizzati (generati da Rust). I test ne passano una versione finta. */
export type Api = typeof commands
export const api: Api = commands

/** Crea un canale di avanzamento che chiama `onMessage` a ogni evento. */
export type ChannelFactory = <T>(onMessage: (message: T) => void) => Channel<T>

export const makeChannel: ChannelFactory = <T>(onMessage: (message: T) => void) => {
  const channel = new Channel<T>()
  channel.onmessage = onMessage
  return channel
}

/**
 * I comandi che falliscono rifiutano la promessa con l'`AppError` serializzato da Rust.
 * Qualunque altra cosa (errore di rete IPC, eccezione JS) diventa un errore interno.
 */
export function toAppError(e: unknown): AppError {
  if (e && typeof e === 'object' && 'code' in e && typeof (e as AppError).code === 'string') {
    const { code, detail } = e as AppError
    return { code, detail: detail ?? null }
  }
  return { code: 'internal', detail: e instanceof Error ? e.message : String(e) }
}
