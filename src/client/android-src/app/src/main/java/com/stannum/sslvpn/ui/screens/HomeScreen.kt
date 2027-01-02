package com.stannum.sslvpn.ui.screens

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.VpnKey
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StageNotice
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.tactilePress
import com.stannum.sslvpn.ui.theme.LocalReducedMotion
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import com.stannum.sslvpn.ui.theme.MotionTokens
import com.stannum.sslvpn.ui.theme.ThemeMode
import uniffi.stannum_android_ffi.MobileSnapshot

private data class BottomNavTab(
    val index: Int,
    val labelRes: Int,
    val icon: ImageVector,
)

@Composable
fun HomeScreen(
    snapshot: MobileSnapshot,
    stage: StageNotice,
    themeMode: ThemeMode,
    repository: StannumRepository,
    onConnectRequested: () -> Unit,
    onDisconnectRequested: () -> Unit,
) {
    val c = LocalStannumColors.current
    val reduced = LocalReducedMotion.current
    var selectedTab by remember { mutableIntStateOf(0) }
    var adminOpen by remember { mutableStateOf(false) }
    var splitRulesOpen by remember { mutableStateOf(false) }

    if (adminOpen) {
        AdminScreen(
            repository = repository,
            onBack = { adminOpen = false },
        )
        return
    }

    val tabs = remember {
        listOf(
            BottomNavTab(0, R.string.tab_connection, Icons.Rounded.VpnKey),
            BottomNavTab(1, R.string.tab_profile, Icons.Rounded.Person),
            BottomNavTab(2, R.string.tab_settings, Icons.Rounded.Settings),
            BottomNavTab(3, R.string.tab_about, Icons.Rounded.Info),
        )
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas),
    ) {
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .statusBarsPadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 14.dp),
        ) {
            Crossfade(
                targetState = selectedTab,
                animationSpec = tween(
                    durationMillis = if (reduced) 0 else MotionTokens.QUICK_MS,
                    easing = MotionTokens.EaseOutStrong,
                ),
                label = "homeTabSwitch",
            ) { tab ->
                when (tab) {
                    0 -> ConnectionTab(
                        snapshot = snapshot,
                        stage = stage,
                        repository = repository,
                        onConnect = onConnectRequested,
                        onDisconnect = onDisconnectRequested,
                        onOpenSplitRules = { splitRulesOpen = true },
                    )
                    1 -> ProfileTab(
                        snapshot = snapshot,
                        repository = repository,
                        onOpenAdmin = { adminOpen = true },
                        onBeforeLogout = onDisconnectRequested,
                    )
                    2 -> SettingsTab(
                        snapshot = snapshot,
                        themeMode = themeMode,
                        repository = repository,
                        onOpenSplitRules = { splitRulesOpen = true },
                    )
                    else -> AboutTab(
                        snapshot = snapshot,
                        repository = repository,
                        onDisconnectBeforeUnbind = onDisconnectRequested,
                    )
                }
            }
        }

        // Translucent-styled Bottom Navigation Bar with 0.5dp hairline top divider
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(c.navBarBg)
                .navigationBarsPadding(),
        ) {
            HorizontalDivider(thickness = 0.5.dp, color = c.borderSubtle)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.SpaceAround,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                tabs.forEach { tab ->
                    val active = selectedTab == tab.index
                    val interaction = remember { MutableInteractionSource() }
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .tactilePress(interaction)
                            .clickable(
                                interactionSource = interaction,
                                indication = null,
                            ) { selectedTab = tab.index }
                            .padding(vertical = 2.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(3.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(width = 52.dp, height = 28.dp)
                                .clip(CircleShape)
                                .background(if (active) c.navIndicator else c.navBarBg),
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = tab.icon,
                                contentDescription = stringResource(tab.labelRes),
                                tint = if (active) c.brand else c.textTertiary,
                                modifier = Modifier.size(20.dp),
                            )
                        }
                        Text(
                            text = stringResource(tab.labelRes),
                            color = if (active) c.textPrimary else c.textTertiary,
                            fontSize = 12.sp,
                            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
    }

    if (splitRulesOpen) {
        SplitRulesSheet(
            snapshot = snapshot,
            repository = repository,
            onDismiss = { splitRulesOpen = false },
        )
    }
}
