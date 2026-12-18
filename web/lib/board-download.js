// The download half of the saved board (lib/board.js builds the object):
// a Blob download of `rusty-board-<scenario>-<board>.json`, shared by the
// auction explorer and the "Bid a deal" page. Browser only; sends nothing.

import { boardFilename } from './board.js'

/** What the build was made from (`build-info.js`, written by web/build.sh), or null when served from source. */
export async function buildInfo() {
  try { return (await import('../build-info.js')).default } catch { return null }
}

/** Download the snapshot as a file; returns the filename. */
export function downloadBoard(snap) {
  const blob = new Blob([`${JSON.stringify(snap, null, 2)}\n`], { type: 'application/json' })
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = boardFilename(snap.board)
  document.body.append(a)
  a.click()
  a.remove()
  setTimeout(() => URL.revokeObjectURL(a.href), 1000)
  return a.download
}
