package ly.anoma.hex.speech

/** A continuous test tone can pass an energy-only voice gate. Ignore startup and
 * release edges, then require both level and waveform to repeat across blocks. */
internal fun stationaryInput(pcm: ShortArray, count: Int, rate: Int): Boolean {
    val block = rate / 50
    if (block < 1 || count < 12 * block) return false
    var stable = 0
    var active = 0
    var previous = 0.0
    var previousCrossings = 0
    for (start in block..count - 2 * block step block) {
        var energy = 0.0
        var crossings = 0
        for (i in start until start + block) {
            energy += pcm[i].toDouble() * pcm[i]
            if ((pcm[i] < 0) != (pcm[i - 1] < 0)) crossings++
        }
        if (energy < block * 10000.0) continue
        active++
        if (kotlin.math.abs(energy - previous) < energy * 0.06 &&
            kotlin.math.abs(crossings - previousCrossings) <= 1) stable++
        previous = energy
        previousCrossings = crossings
    }
    return active >= 8 && stable >= (active - 1) * 0.92
}
