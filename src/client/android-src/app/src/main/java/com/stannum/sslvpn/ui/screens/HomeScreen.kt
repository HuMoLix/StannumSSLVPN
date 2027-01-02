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
import androidx.compose.material.icons.automirrored.outlined.Logout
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
import androidx.compose.ui.draw.shadow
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
import com.stannum.sslvpn.ui.components.DesktopIconButton
import com.stannum.sslvpn.ui.components.DesktopSecondaryButton
import com.stannum.sslvpn.ui.components.IconHoverTone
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

private data class DesktopNavTab(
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
    val statusTextColor = when (snapshot.status) {
        MobileConnectionStatus.ONLINE -> c.success
        MobileConnectionStatus.CONNECTING -> c.brand
        MobileConnectionStatus.DISCONNECTING -> c.warning
        else -> c.textTertiary
    }
    val statusText = when (snapshot.status) {
        MobileConnectionStatus.ONLINE -> stringResource(R.string.status_online)
        MobileConnectionStatus.CONNECTING -> stringResource(R.string.status_connecting)
        else -> stringResource(R.string.status_offline)
    }

    val tabs = remember {
        listOf(
            DesktopNavTab(0, R.string.tab_connection, Icons.Outlined.VerifiedUser),
            DesktopNavTab(1, R.string.tab_profile, Icons.Outlined.Person),
            DesktopNavTab(2, R.string.tab_settings, Icons.Outlined.Tune),
            DesktopNavTab(3, R.string.tab_about, Icons.Outlined.Info),
        )
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas),
    ) {
        // Top Desktop Sidebar-DNA Chrome Bar (#ECEEF2 / #1C1E22)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(c.chromeBg)
                .statusBarsPadding(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 9.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                // Identity Pill (mirrors .sidebar-identity)
                Row(
                    modifier = Modifier
                        .weight(1f, fill = false)
                        .clip(RoundedCornerShape(10.dp))
                        .background(c.identityBg)
                        .clickable { selectedTab = 1 }
                        .padding(horizontal = 9.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(9.dp),
                ) {
                    UserAvatarView(
                        bitmap = avatarBitmap,
                        sizeDp = 32.dp,
                        iconSizeDp = 17.dp,
                    )
                    Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
                        Text(
                            text = snapshot.username.ifBlank { "—" },
                            color = c.textPrimary,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(6.dp)
                                    .clip(CircleShape)
                                    .background(statusDotColor),
                            )
                            Text(
                                text = statusText,
                                color = statusTextColor,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                            )
                        }
                    }
                }

                // Right chrome actions: Admin pill (if admin) + Logout button
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    if (isAdmin) {
                        Row(
                            modifier = Modifier
                                .height(30.dp)
                                .clip(RoundedCornerShape(8.dp))
                                .background(c.navActiveBg.copy(alpha = if (c.isDark) 0.7f else 0.85f))
                                .border(0.75.dp, c.borderSubtle, RoundedCornerShape(8.dp))
                                .clickable { adminOpen = true }
                                .padding(horizontal = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(5.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.GridView,
                                contentDescription = null,
                                tint = c.brand,
                                modifier = Modifier.size(14.dp),
                            )
                            Text(
                                text = stringResource(R.string.admin_title),
                                color = c.textPrimary,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Medium,
                                maxLines = 1,
                            )
                        }
                    }
                    DesktopIconButton(
                        icon = Icons.AutoMirrored.Outlined.Logout,
                        contentDescription = stringResource(R.string.action_logout),
                        tint = c.textTertiary,
                        hoverTone = IconHoverTone.DANGER,
                        size = 30.dp,
                        iconSize = 16.dp,
                        onClick = { logoutDialogOpen = true },
                    )
                }
            }
            HorizontalDivider(thickness = 1.dp, color = c.chromeDivider)
        }

        // Scrollable Detail Stage
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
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
                        onOpenAdmin = if (isAdmin) { { adminOpen = true } } else null,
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

        // Bottom Desktop Navigation Bar (#ECEEF2 / #1C1E22 with elevated white active card)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(c.chromeBg)
                .navigationBarsPadding(),
        ) {
            HorizontalDivider(thickness = 1.dp, color = c.chromeDivider)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 10.dp, vertical = 7.dp),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                tabs.forEach { tab ->
                    val active = selectedTab == tab.index
                    val interaction = remember { MutableInteractionSource() }
                    val shape = RoundedCornerShape(8.dp)
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .tactilePress(interaction)
                            .then(
                                if (active && !c.isDark) {
                                    Modifier.shadow(
                                        elevation = 1.dp,
                                        shape = shape,
                                        ambientColor = Color(0x160F172A),
                                        spotColor = Color(0x120F172A),
                                    )
                                } else {
                                    Modifier
                                },
                            )
                            .clip(shape)
                            .background(if (active) c.navActiveBg else Color.Transparent)
                            .then(
                                if (active) Modifier.border(0.75.dp, c.navActiveBorder, shape)
                                else Modifier,
                            )
                            .clickable(
                                interactionSource = interaction,
                                indication = null,
                            ) { selectedTab = tab.index }
                            .padding(vertical = 7.dp, horizontal = 4.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(3.dp),
                    ) {
                        Icon(
                            imageVector = tab.icon,
                            contentDescription = stringResource(tab.labelRes),
                            tint = if (active) c.brand else c.textSecondary,
                            modifier = Modifier.size(18.dp),
                        )
                        Text(
                            text = stringResource(tab.labelRes),
                            color = if (active) c.brand else c.textSecondary,
                            fontSize = 11.5.sp,
                            fontWeight = FontWeight.Medium,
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
                    height = 30.dp,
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
