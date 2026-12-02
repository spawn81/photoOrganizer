import type { DateSource, PlanStatus } from '../bindings'

/** Chiave di traduzione del nome di uno stato del piano. */
export function statusKey(status: PlanStatus): string {
  switch (status) {
    case 'Ok':
      return 'status.ok'
    case 'Conflict':
      return 'status.conflict'
    case 'Duplicate':
      return 'status.duplicate'
    case 'NoDate':
      return 'status.noDate'
    case 'Ignored':
      return 'status.ignored'
    case 'AlreadyInPlace':
      return 'status.alreadyInPlace'
  }
}

/** Chiave di traduzione della fonte della data. */
export function sourceKey(source: DateSource): string {
  switch (source) {
    case 'Exif':
      return 'source.exif'
    case 'VideoMeta':
      return 'source.videoMeta'
    case 'FileName':
      return 'source.fileName'
    case 'Modified':
      return 'source.modified'
  }
}

export const ALL_STATUSES: readonly PlanStatus[] = [
  'Ok',
  'Conflict',
  'Duplicate',
  'NoDate',
  'Ignored',
  'AlreadyInPlace',
]
