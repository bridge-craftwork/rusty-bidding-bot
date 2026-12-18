// Seats and table orientation.
//
// Two orientations are supported (decided 2026-12-09):
//   'viewer'  — the viewer's seat is at the bottom, partner opposite. Students.
//   'compass' — South is at the bottom whatever the viewer's seat. Teacher views,
//               the recording window, and A1's projector (matches printed lessons).

export const SEATS = ['N', 'E', 'S', 'W']
export const SEAT_NAME = { N: 'North', E: 'East', S: 'South', W: 'West' }
export const ORIENTATIONS = ['viewer', 'compass']

export const nextSeat = (s, k = 1) => SEATS[(SEATS.indexOf(s) + k + 4 * 8) % 4]
export const partnerOf = (s) => nextSeat(s, 2)
export const lhoOf = (s) => nextSeat(s, 1)
export const rhoOf = (s) => nextSeat(s, 3)
export const sideOf = (s) => (s === 'N' || s === 'S' ? 'ns' : 'ew')

/** The seat at the bottom of the screen. */
export const anchorSeat = (viewer, orientation) => (orientation === 'viewer' ? viewer || 'S' : 'S')

/** Which seat sits at each screen position. */
export function screenSeats(viewer, orientation) {
  const b = anchorSeat(viewer, orientation)
  return { bottom: b, left: lhoOf(b), top: partnerOf(b), right: rhoOf(b) }
}

/** Inverse of screenSeats: seat → screen position. */
export function seatPositions(viewer, orientation) {
  const s = screenSeats(viewer, orientation)
  return Object.fromEntries(Object.entries(s).map(([pos, seat]) => [seat, pos]))
}

/** The viewer's relation to a seat, for labels. */
export function relation(viewer, seat) {
  if (!viewer) return null
  if (seat === viewer) return 'You'
  if (seat === partnerOf(viewer)) return 'Partner'
  if (seat === lhoOf(viewer)) return 'LHO'
  return 'RHO'
}
