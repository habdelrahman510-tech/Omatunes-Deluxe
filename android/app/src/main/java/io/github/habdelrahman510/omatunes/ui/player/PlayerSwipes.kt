package io.github.habdelrahman510.omatunes.ui.player

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.unit.dp
import kotlin.math.abs

/**
 * Horizontal and vertical swipes with a tap fallback, for the player surfaces.
 *
 * Left goes to the next song and right to the previous one, as asked for — the reverse of
 * the usual carousel convention, and deliberately so. The gesture only claims the pointer
 * once it passes touch slop on one axis, and it backs off entirely if a child (a button, a
 * seek bar) has already consumed the movement. That is what keeps the timeline scrubbing
 * while the rest of the screen still swipes.
 */
fun Modifier.playerSwipes(
    onSwipeRight: () -> Unit,
    onSwipeLeft: () -> Unit,
    onSwipeUp: (() -> Unit)? = null,
    onSwipeDown: (() -> Unit)? = null,
    onTap: (() -> Unit)? = null,
    trigger: androidx.compose.ui.unit.Dp = 56.dp,
): Modifier = pointerInput(onSwipeRight, onSwipeLeft, onSwipeUp, onSwipeDown, onTap, trigger) {
    val threshold = trigger.toPx()
    val slop = viewConfiguration.touchSlop
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false)
        var dx = 0f
        var dy = 0f
        var axis = 0 // 0 undecided, 1 horizontal, 2 vertical
        var consumed = false

        while (true) {
            val event = awaitPointerEvent()
            val change = event.changes.firstOrNull { it.id == down.id } ?: break
            if (change.isConsumed) {
                consumed = true
                break
            }
            val delta = change.positionChange()
            dx += delta.x
            dy += delta.y
            if (axis == 0 && (abs(dx) > slop || abs(dy) > slop)) {
                axis = if (abs(dx) >= abs(dy)) 1 else 2
            }
            if (axis != 0) change.consume()
            if (!change.pressed) break
        }

        if (consumed) return@awaitEachGesture

        when (axis) {
            1 -> when {
                dx >= threshold -> onSwipeRight()
                dx <= -threshold -> onSwipeLeft()
            }

            2 -> when {
                dy <= -threshold -> onSwipeUp?.invoke()
                dy >= threshold -> onSwipeDown?.invoke()
            }

            else -> onTap?.invoke()
        }
    }
}
