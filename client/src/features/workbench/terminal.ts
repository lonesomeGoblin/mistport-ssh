export type Run = [style: string, text: string]
export interface Piece {
  style: string
  text: string
  match: number
}

export function findRuns(runs: Run[], query: string) {
  const pieces: Piece[] = []
  let count = 0
  const needle = query.toLowerCase()
  for (const [kind, text] of runs) {
    const style = kind ? 't-' + kind : ''
    let offset = 0
    if (needle) {
      const value = text.toLowerCase()
      for (let found = value.indexOf(needle); found !== -1; found = value.indexOf(needle, offset)) {
        if (found > offset) pieces.push({ text: text.slice(offset, found), style, match: -1 })
        offset = found + needle.length
        pieces.push({ text: text.slice(found, offset), style, match: count++ })
      }
    }
    if (offset < text.length) pieces.push({ text: text.slice(offset), style, match: -1 })
  }
  return { pieces, count }
}
