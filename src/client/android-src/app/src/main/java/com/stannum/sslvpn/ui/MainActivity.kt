package com.stannum.sslvpn.ui

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.res.Configuration
import android.graphics.Color
import android.net.VpnService
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import com.stannum.sslvpn.StannumApp
import com.stannum.sslvpn.ui.components.LoginBackdropCanvas
import com.stannum.sslvpn.ui.components.SonnerToastHost
import com.stannum.sslvpn.ui.screens.HomeScreen
import com.stannum.sslvpn.ui.screens.LoginScreen
import com.stannum.sslvpn.ui.theme.LocalReducedMotion
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import com.stannum.sslvpn.ui.theme.MotionTokens
import com.stannum.sslvpn.ui.theme.StannumTheme
import com.stannum.sslvpn.ui.theme.ThemeMode
import com.stannum.sslvpn.vpn.StannumVpnService
import java.util.Locale

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val repo = (application as StannumApp).repository

        setContent {
            val snapshot by repo.snapshot.collectAsState()
            val stage by repo.stage.collectAsState()
            val toast by repo.toast.collectAsState()
            val themeMode by repo.themeMode.collectAsState()
            val restoringSession by repo.restoringSession.collectAsState()
            val systemDark = isSystemInDarkTheme()
            val darkTheme = when (themeMode) {
                ThemeMode.SYSTEM -> systemDark
                ThemeMode.LIGHT -> false
                ThemeMode.DARK -> true
            }
            val reducedMotion = remember {
                Settings.Global.getFloat(
                    contentResolver,
                    Settings.Global.ANIMATOR_DURATION_SCALE,
                    1f,
                ) == 0f
            }

            SideEffect {
                val style = if (darkTheme) {
                    SystemBarStyle.dark(Color.TRANSPARENT)
                } else {
                    SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
                }
                enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
            }

            val localizedContext = rememberLocalizedContext(snapshot.language)

            CompositionLocalProvider(
                LocalContext provides localizedContext,
                LocalReducedMotion provides reducedMotion,
            ) {
                StannumTheme(themeMode = themeMode) {
                    val notifPermission = rememberLauncherForActivityResult(
                        ActivityResultContracts.RequestPermission(),
                    ) { }

                    val vpnPermission = rememberLauncherForActivityResult(
                        ActivityResultContracts.StartActivityForResult(),
                    ) { result ->
                        if (result.resultCode == Activity.RESULT_OK) {
                            StannumVpnService.startConnect(this@MainActivity)
                        }
                    }

                    LaunchedEffect(Unit) {
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                            notifPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
                        }
                    }

                    Box(modifier = Modifier.fillMaxSize()) {
                        if (restoringSession && !snapshot.authenticated) {
                            val c = LocalStannumColors.current
                            Box(
                                modifier = Modifier.fillMaxSize(),
                                contentAlignment = Alignment.Center,
                            ) {
                                LoginBackdropCanvas(modifier = Modifier.fillMaxSize())
                                CircularProgressIndicator(
                                    color = c.brand,
                                    strokeWidth = androidx.compose.ui.unit.Dp(2.5f),
                                )
                            }
                        } else Crossfade(
                            targetState = snapshot.authenticated,
                            animationSpec = tween(
                                durationMillis = if (reducedMotion) 0 else MotionTokens.STANDARD_MS,
                                easing = MotionTokens.EaseOutStrong,
                            ),
                            label = "authSwitch",
                        ) { authed ->
                            if (!authed) {
                                LoginScreen(
                                    snapshot = snapshot,
                                    stage = stage,
                                    repository = repo,
                                )
                            } else {
                                HomeScreen(
                                    snapshot = snapshot,
                                    stage = stage,
                                    themeMode = themeMode,
                                    repository = repo,
                                    onConnectRequested = {
                                        val prepare = VpnService.prepare(this@MainActivity)
                                        if (prepare != null) {
                                            vpnPermission.launch(prepare)
                                        } else {
                                            StannumVpnService.startConnect(this@MainActivity)
                                        }
                                    },
                                    onDisconnectRequested = {
                                        StannumVpnService.startDisconnect(this@MainActivity)
                                    },
                                )
                            }
                        }

                        SonnerToastHost(
                            toast = toast,
                            onDismiss = { repo.dismissToast() },
                            modifier = Modifier
                                .align(Alignment.TopCenter)
                                .windowInsetsPadding(WindowInsets.safeDrawing),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun rememberLocalizedContext(languageTag: String): Context {
    val base = LocalContext.current
    return remember(base, languageTag) {
        if (languageTag.isBlank() || languageTag == "system") {
            base
        } else {
            val locale = Locale.forLanguageTag(languageTag)
            val cfg = Configuration(base.resources.configuration).apply {
                setLocale(locale)
            }
            base.createConfigurationContext(cfg)
        }
    }
}
