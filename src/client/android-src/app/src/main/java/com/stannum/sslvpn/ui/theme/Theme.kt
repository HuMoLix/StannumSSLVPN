package com.stannum.sslvpn.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

enum class ThemeMode(val key: String) {
    SYSTEM("system"),
    LIGHT("light"),
    DARK("dark"),
    ;

    companion object {
        fun fromKey(raw: String?): ThemeMode = when (raw) {
            "light" -> LIGHT
            "dark" -> DARK
            else -> SYSTEM
        }
    }
}

enum class IconTileTone { BLUE, GREEN, INDIGO, SLATE, AMBER, RED }

@Immutable
data class StannumColors(
    val isDark: Boolean,
    val canvas: Color,
    val surface: Color,
    val surfaceElevated: Color,
    val subtle: Color,
    val borderSubtle: Color,
    val borderDefault: Color,
    val rowDivider: Color,
    val brand: Color,
    val brandSoft: Color,
    val onBrand: Color,
    val success: Color,
    val successDot: Color,
    val successBg: Color,
    val warning: Color,
    val warningBg: Color,
    val danger: Color,
    val dangerBg: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val textTertiary: Color,
    val textDisabled: Color,
    val segBg: Color,
    val segActive: Color,
    val navBarBg: Color,
    val navIndicator: Color,
    val tileBlueBg: Color,
    val tileBlueFg: Color,
    val tileGreenBg: Color,
    val tileGreenFg: Color,
    val tileIndigoBg: Color,
    val tileIndigoFg: Color,
    val tileSlateBg: Color,
    val tileSlateFg: Color,
    val tileAmberBg: Color,
    val tileAmberFg: Color,
    val tileRedBg: Color,
    val tileRedFg: Color,
) {
    fun tileColors(tone: IconTileTone): Pair<Color, Color> = when (tone) {
        IconTileTone.BLUE -> tileBlueBg to tileBlueFg
        IconTileTone.GREEN -> tileGreenBg to tileGreenFg
        IconTileTone.INDIGO -> tileIndigoBg to tileIndigoFg
        IconTileTone.SLATE -> tileSlateBg to tileSlateFg
        IconTileTone.AMBER -> tileAmberBg to tileAmberFg
        IconTileTone.RED -> tileRedBg to tileRedFg
    }
}

private val LightStannumColors = StannumColors(
    isDark = false,
    canvas = Color(0xFFF5F5F7),
    surface = Color(0xFFFFFFFF),
    surfaceElevated = Color(0xFFFFFFFF),
    subtle = Color(0xFFF2F4F7),
    borderSubtle = Color(0x120F172A),
    borderDefault = Color(0x1F0F172A),
    rowDivider = Color(0x100F172A),
    brand = Color(0xFF0B57D0),
    brandSoft = Color(0x170B57D0),
    onBrand = Color.White,
    success = Color(0xFF15803D),
    successDot = Color(0xFF22C55E),
    successBg = Color(0x1A16A34A),
    warning = Color(0xFFB45309),
    warningBg = Color(0x21F59E0B),
    danger = Color(0xFFDC2626),
    dangerBg = Color(0xFFFEF2F2),
    textPrimary = Color(0xFF111827),
    textSecondary = Color(0xFF4B5563),
    textTertiary = Color(0xFF5E6673),
    textDisabled = Color(0xFF9CA3AF),
    segBg = Color(0xFFE5E7EB),
    segActive = Color(0xFFFFFFFF),
    navBarBg = Color(0xFFF8F9FB),
    navIndicator = Color(0x1A0B57D0),
    tileBlueBg = Color(0x1A0B57D0),
    tileBlueFg = Color(0xFF0B57D0),
    tileGreenBg = Color(0x1A16A34A),
    tileGreenFg = Color(0xFF15803D),
    tileIndigoBg = Color(0x1A4F46E5),
    tileIndigoFg = Color(0xFF4338CA),
    tileSlateBg = Color(0x1C475569),
    tileSlateFg = Color(0xFF334155),
    tileAmberBg = Color(0x1CD97706),
    tileAmberFg = Color(0xFFB45309),
    tileRedBg = Color(0x17DC2626),
    tileRedFg = Color(0xFFDC2626),
)

private val DarkStannumColors = StannumColors(
    isDark = true,
    canvas = Color(0xFF121316),
    surface = Color(0xFF1C1E24),
    surfaceElevated = Color(0xFF22252C),
    subtle = Color(0xFF2A2D35),
    borderSubtle = Color(0x14FFFFFF),
    borderDefault = Color(0x22FFFFFF),
    rowDivider = Color(0x12FFFFFF),
    brand = Color(0xFF4A90FF),
    brandSoft = Color(0x244A90FF),
    onBrand = Color.White,
    success = Color(0xFF30D158),
    successDot = Color(0xFF30D158),
    successBg = Color(0x2130D158),
    warning = Color(0xFFFFB340),
    warningBg = Color(0x24FFB340),
    danger = Color(0xFFFF5A52),
    dangerBg = Color(0x21FF453A),
    textPrimary = Color(0xFFF3F4F6),
    textSecondary = Color(0xFFA1A7B3),
    textTertiary = Color(0xFF87909F),
    textDisabled = Color(0xFF6B7280),
    segBg = Color(0xFF141518),
    segActive = Color(0xFF2E313A),
    navBarBg = Color(0xFF17191E),
    navIndicator = Color(0x264A90FF),
    tileBlueBg = Color(0x294A90FF),
    tileBlueFg = Color(0xFF60A5FA),
    tileGreenBg = Color(0x2630D158),
    tileGreenFg = Color(0xFF30D158),
    tileIndigoBg = Color(0x29818CF8),
    tileIndigoFg = Color(0xFFA5B4FC),
    tileSlateBg = Color(0x2694A3B8),
    tileSlateFg = Color(0xFFCBD5E1),
    tileAmberBg = Color(0x26FFB340),
    tileAmberFg = Color(0xFFFFB340),
    tileRedBg = Color(0x26FF453A),
    tileRedFg = Color(0xFFFF6961),
)

val LocalStannumColors = staticCompositionLocalOf { LightStannumColors }

val StannumIndigo = Color(0xFF0B57D0)
val StannumEmerald = Color(0xFF22C55E)
val StannumAmber = Color(0xFFF59E0B)
val StannumRose = Color(0xFFDC2626)

private val StannumTypography = Typography(
    headlineMedium = TextStyle(
        fontSize = 26.sp,
        lineHeight = 32.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = (-0.52).sp,
    ),
    titleLarge = TextStyle(
        fontSize = 22.sp,
        lineHeight = 28.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = (-0.44).sp,
    ),
    titleMedium = TextStyle(
        fontSize = 16.sp,
        lineHeight = 22.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = (-0.16).sp,
    ),
    titleSmall = TextStyle(
        fontSize = 14.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.Medium,
        letterSpacing = 0.sp,
    ),
    bodyMedium = TextStyle(
        fontSize = 14.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.Normal,
        letterSpacing = 0.sp,
    ),
    bodySmall = TextStyle(
        fontSize = 12.5.sp,
        lineHeight = 17.sp,
        fontWeight = FontWeight.Normal,
        letterSpacing = 0.sp,
    ),
    labelMedium = TextStyle(
        fontSize = 12.sp,
        lineHeight = 16.sp,
        fontWeight = FontWeight.Medium,
        letterSpacing = 0.2.sp,
    ),
    labelSmall = TextStyle(
        fontSize = 12.sp,
        lineHeight = 16.sp,
        fontWeight = FontWeight.Normal,
        letterSpacing = 0.2.sp,
    ),
)

@Composable
fun StannumTheme(
    themeMode: ThemeMode = ThemeMode.SYSTEM,
    content: @Composable () -> Unit,
) {
    val darkTheme = when (themeMode) {
        ThemeMode.SYSTEM -> isSystemInDarkTheme()
        ThemeMode.LIGHT -> false
        ThemeMode.DARK -> true
    }
    val palette = if (darkTheme) DarkStannumColors else LightStannumColors
    val m3Scheme = if (darkTheme) {
        darkColorScheme(
            primary = palette.brand,
            onPrimary = palette.onBrand,
            secondary = palette.successDot,
            error = palette.danger,
            background = palette.canvas,
            surface = palette.surface,
            surfaceVariant = palette.subtle,
            onBackground = palette.textPrimary,
            onSurface = palette.textPrimary,
            onSurfaceVariant = palette.textSecondary,
            outline = palette.borderDefault,
            outlineVariant = palette.borderSubtle,
        )
    } else {
        lightColorScheme(
            primary = palette.brand,
            onPrimary = palette.onBrand,
            secondary = palette.successDot,
            error = palette.danger,
            background = palette.canvas,
            surface = palette.surface,
            surfaceVariant = palette.subtle,
            onBackground = palette.textPrimary,
            onSurface = palette.textPrimary,
            onSurfaceVariant = palette.textSecondary,
            outline = palette.borderDefault,
            outlineVariant = palette.borderSubtle,
        )
    }

    CompositionLocalProvider(LocalStannumColors provides palette) {
        MaterialTheme(
            colorScheme = m3Scheme,
            typography = StannumTypography,
            content = content,
        )
    }
}
