import UIKit

extension FullKeyboardEngine {
    /// Apple's callout replaces the key's pop-up about 382 ms after it appeared (iOS 27.2, 60 fps
    /// recordings); Hex's took 420 at 0.4 s, a frame later to show.
    static let accentHoldDelay: TimeInterval = 0.36
    /// How far below the held key's middle a finger lets go to close the callout untyped.
    static let accentCancelDrop: CGFloat = 57.5
    static let accentSlop: CGFloat = 10
    static let trackpadActivationDistance: CGFloat = 10
    /// The dictation bar's space bar moves the cursor a character per this many points.
    static let trackpadPointsPerCharacter: CGFloat = 7.5
    /// Holding the space bar this long without sliding starts the trackpad, as Apple's does;
    /// letting go then types no space. A slide moves the cursor only after it; before it, a
    /// slide is still a tap, or with two or more languages a language swipe.
    /// Apple's space bar turns into the trackpad 330 to 365 ms after touch-down (iOS 27.2, the
    /// cursor's first move after holds of 250 to 550 ms), and travel before then doesn't count.
    static let trackpadHoldDelay: TimeInterval = 0.35
    /// A finger on the strip's bottom 8 pt rim this soon after a key went down or came up (or
    /// while one is down) types the row-1 key below it (`takesStripTouch(at:)`).
    static let stripTouchGuard: TimeInterval = 0.12
    /// How far past its `hitFrame` an unclaimed character touch must slide before re-anchoring
    /// onto a neighbouring character key.
    static let characterBorderCushion: CGFloat = 12.5
    /// How far along the space bar a language swipe must go; a shorter one types a space.
    static let languageSwipeDistance: CGFloat = 40
}
