package com.stannum.sslvpn.ui.theme

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.runtime.staticCompositionLocalOf

/**
 * Motion tokens aligned with Emil Kowalski's design engineering rules:
 * - Strong custom ease-out for UI entrances and state feedback (never `ease-in`).
 * - Drawer/sheet curve matching the iOS springless settle.
 * - Critically damped spring default; slight bounce reserved strictly for momentum release.
 * - UI transitions stay under 300ms (sheets/modals/toasts are the documented exceptions).
 */
object MotionTokens {
    val EaseOutStrong = CubicBezierEasing(0.23f, 1f, 0.32f, 1f)
    val EaseInOutStrong = CubicBezierEasing(0.77f, 0f, 0.175f, 1f)
    val EaseDrawer = CubicBezierEasing(0.32f, 0.72f, 0f, 1f)

    val SpringSnappy = spring<Float>(
        dampingRatio = Spring.DampingRatioNoBouncy,
        stiffness = Spring.StiffnessMedium,
    )
    val SpringMomentum = spring<Float>(
        dampingRatio = 0.82f,
        stiffness = Spring.StiffnessMediumLow,
    )

    const val PRESS_MS = 140
    const val QUICK_MS = 160
    const val STANDARD_MS = 220
    const val EXIT_MS = 180
    const val SLIDE_PILL_MS = 240
    const val TOAST_MS = 260
    const val HOLD_CONFIRM_MS = 1500

    const val PRESS_SCALE = 0.97f
    const val ENTER_SCALE = 0.95f
}

val LocalReducedMotion = staticCompositionLocalOf { false }
