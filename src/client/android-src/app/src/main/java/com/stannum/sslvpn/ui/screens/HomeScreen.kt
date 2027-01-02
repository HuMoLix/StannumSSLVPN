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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.GridView
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.Person
import androidx.compose.material.icons.outlined.Tune
import androidx.compose.material.icons.outlined.VerifiedUser
import androidx.compose.material.icons.rounded.WarningAmber
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StageNotice
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.DesktopCheckbox
import com.stannum.sslvpn.ui.components.DesktopDangerSolidButton
import com.stannum.sslvpn.ui.components.DesktopSecondaryButton
import com.stannum.sslvpn.ui.components.StannumDialog
import com.stannum.sslvpn.ui.components.UserAvatarView
import com.stannum.sslvpn.ui.components.tactilePress
import com.stannum.sslvpn.ui.theme.LocalReducedMotion
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import com.stannum.sslvpn.ui.theme.MotionTokens
import com.stannum.sslvpn.ui.theme.ThemeMode
import kotlinx.coroutines.launch
import uniffi.stannum_android_ffi.MobileConnectionStatus
import uniffi.stannum_android_ffi.MobileSnapshot

private data class GoogleNavTab(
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
    val scope = rememberCoroutineScope()
    val avatarBitmap by repository.avatarBitmap.collectAsState()

    var selectedTab by remember { mutableIntStateOf(0) }
    var adminOpen by remember { mutableStateOf(false) }
    var splitRulesOpen by remember { mutableStateOf(false) }
    var logoutDialogOpen by remember { mutableStateOf(false) }

    if (adminOpen) {
        AdminScreen(
            repository = repository,
            onBack = { adminOpen = false },
        )
        return
    }

    val isAdmin = snapshot.role == "超级管理员" || snapshot.role == "管理员"
    val statusDotColor = when (snapshot.status) {
        MobileConnectionStatus.ONLINE -> c.successDot
        MobileConnectionStatus.CONNECTING -> c.brand
        MobileConnectionStatus.DISCONNECTING -> c.warning
        else -> c.textDisabled
    }

    val tabs = remember {
        listOf(
            GoogleNavTab(0, R.string.tab_connection, Icons.Outlined.VerifiedUser),
            GoogleNavTab(1, R.string.tab_profile, Icons.Outlined.Person),
            GoogleNavTab(2, R.string.tab_settings, Icons.Outlined.Tune),
            GoogleNavTab(3, R.string.tab_about, Icons.Outlined.Info),
        )
    }

    val topTitle = when (selectedTab) {
        0 -> "Stannum"
        1 -> stringResource(R.string.tab_profile)
        2 -> stringResource(R.string.tab_settings)
        else -> stringResource(R.string.tab_about)
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas),
    ) {
        // Clean Airy Google-Style Top App Bar (blends on canvas)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .statusBarsPadding()
                .height(60.dp)
                .padding(horizontal = 20.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = topTitle,
                color = c.textPrimary,
                fontSize = 22.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = (-0.44).sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                if (isAdmin) {
                    val adminInteraction = remember { MutableInteractionSource() }
                    Box(
                        modifier = Modifier
                            .size(36.dp)
                            .tactilePress(adminInteraction)
                            .clip(CircleShape)
                            .background(c.brandSoft)
                            .clickable(
                                interactionSource = adminInteraction,
                                indication = null,
                            ) { adminOpen = true },
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            imageVector = Icons.Outlined.GridView,
                            contentDescription = stringResource(R.string.admin_title),
                            tint = c.brand,
                            modifier = Modifier.size(18.dp),
                        )
                    }
                }

                // Google Account-style Avatar with live status dot
                val avatarInteraction = remember { MutableInteractionSource() }
                Box(
                    modifier = Modifier
                        .size(38.dp)
                        .tactilePress(avatarInteraction)
                        .clickable(
                            interactionSource = avatarInteraction,
                            indication = null,
                        ) { selectedTab = 1 },
                ) {
                    UserAvatarView(
                        bitmap = avatarBitmap,
                        sizeDp = 36.dp,
                        iconSizeDp = 19.dp,
                        modifier = Modifier.align(Alignment.Center),
                    )
                    Box(
                        modifier = Modifier
                            .size(12.dp)
                            .align(Alignment.BottomEnd)
                            .clip(CircleShape)
                            .background(c.canvas)
                            .padding(1.5.dp)
                            .clip(CircleShape)
                            .background(statusDotColor),
                    )
                }
            }
        }

        // Scrollable Content Stage
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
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
                        onOpenAdmin = if (isAdmin) { { adminOpen = true } } else null,
                        onRequestLogout = { logoutDialogOpen = true },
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

        // Google Material 3 Bottom Navigation Bar with Active Pill Indicator
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(if (c.isDark) c.chromeBg else c.surface)
                .navigationBarsPadding(),
        ) {
            HorizontalDivider(thickness = 0.5.dp, color = c.borderSubtle)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 10.dp, vertical = 9.dp),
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
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(width = 56.dp, height = 30.dp)
                                .clip(CircleShape)
                                .background(if (active) c.brandSoft else Color.Transparent),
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
                            fontSize = 11.5.sp,
                            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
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

    if (logoutDialogOpen) {
        var clearSaved by remember { mutableStateOf(false) }
        StannumDialog(
            title = stringResource(R.string.logout_title),
            onDismiss = { logoutDialogOpen = false },
            footer = {
                DesktopSecondaryButton(
                    text = stringResource(R.string.common_cancel),
                    compact = true,
                    onClick = { logoutDialogOpen = false },
                )
                DesktopDangerSolidButton(
                    text = stringResource(R.string.action_logout),
                    height = 32.dp,
                    onClick = {
                        logoutDialogOpen = false
                        onDisconnectRequested()
                        scope.launch { repository.logout(clearSaved) }
                    },
                )
            },
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(c.warningBg),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.WarningAmber,
                        contentDescription = null,
                        tint = c.warning,
                        modifier = Modifier.size(19.dp),
                    )
                }
                Text(
                    text = stringResource(R.string.logout_confirm_title),
                    color = c.textPrimary,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Medium,
                )
            }
            Text(
                text = stringResource(R.string.logout_desc),
                color = c.textSecondary,
                fontSize = 12.5.sp,
                modifier = Modifier.padding(start = 48.dp),
            )
            Row(
                modifier = Modifier
                    .padding(start = 48.dp, top = 4.dp)
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                    ) { clearSaved = !clearSaved },
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(7.dp),
            ) {
                DesktopCheckbox(
                    checked = clearSaved,
                    onCheckedChange = { clearSaved = it },
                )
                Text(
                    text = stringResource(R.string.logout_clear_password),
                    color = c.textSecondary,
                    fontSize = 12.5.sp,
                )
            }
        }
    }
}
