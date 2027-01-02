package com.stannum.sslvpn.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

val StannumIndigo = Color(0xFF4552DF)
val StannumEmerald = Color(0xFF22C55E)
val StannumAmber = Color(0xFFF59E0B)
val StannumRose = Color(0xFFEF4444)

private val LightColors = lightColorScheme(
    primary = StannumIndigo,
    onPrimary = Color.White,
    secondary = StannumEmerald,
    background = Color(0xFFF5F6FA),
    surface = Color.White,
)

private val DarkColors = darkColorScheme(
    primary = Color(0xFF6B77F5),
    onPrimary = Color.White,
    secondary = StannumEmerald,
    background = Color(0xFF0F1117),
    surface = Color(0xFF171A23),
)

@Composable
fun StannumTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    MaterialTheme(
        colorScheme = if (darkTheme) DarkColors else LightColors,
        content = content,
    )
}
