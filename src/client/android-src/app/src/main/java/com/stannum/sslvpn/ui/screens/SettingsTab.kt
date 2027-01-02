package com.stannum.sslvpn.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.painter.Painter
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.DesktopLinkButton
import com.stannum.sslvpn.ui.components.DesktopSecondaryButton
import com.stannum.sslvpn.ui.components.DesktopSwitch
import com.stannum.sslvpn.ui.components.GroupSectionLabel
import com.stannum.sslvpn.ui.components.IconTile
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.SlidingSegmentedControl
import com.stannum.sslvpn.ui.components.StannumCard
import com.stannum.sslvpn.ui.components.StannumDialog
import com.stannum.sslvpn.ui.theme.IconTileTone
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import com.stannum.sslvpn.ui.theme.MotionTokens
import com.stannum.sslvpn.ui.theme.ThemeMode
import kotlinx.coroutines.launch
import uniffi.stannum_android_ffi.MobileConnectionStatus
import uniffi.stannum_android_ffi.MobileSnapshot
import uniffi.stannum_android_ffi.MobileTunnelEngine
import uniffi.stannum_android_ffi.MobileTunnelMode

@Composable
fun SettingsTab(
    snapshot: MobileSnapshot,
    themeMode: ThemeMode,
    repository: StannumRepository,
    onOpenSplitRules: () -> Unit,
) {
    val c = LocalStannumColors.current
    val scope = rememberCoroutineScope()
    val engineLocked = snapshot.status != MobileConnectionStatus.OFFLINE
    var langDialogOpen by remember { mutableStateOf(false) }

    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        // General Group (zero redundant subtitles; title lives in HomeScreen top bar)
        Column {
            GroupSectionLabel(stringResource(R.string.settings_group_general))
            StannumCard(cornerRadius = 20.dp) {
                DesktopSwitchSettingRow(
                    painter = painterResource(R.drawable.ic_sn_reconnect),
                    tone = IconTileTone.GREEN,
                    title = stringResource(R.string.setting_auto_reconnect),
                    checked = snapshot.autoReconnect,
                    onCheckedChange = { scope.launch { repository.updateSettings(autoReconnect = it) } },
                )
                InsetDivider(hasIconTile = true)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 13.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        IconTile(painterResource(R.drawable.ic_sn_moon), IconTileTone.INDIGO)
                        Text(
                            text = stringResource(R.string.settings_theme),
                            color = c.textPrimary,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                    SlidingSegmentedControl(
                        options = listOf(
                            ThemeMode.SYSTEM to stringResource(R.string.theme_system),
                            ThemeMode.LIGHT to stringResource(R.string.theme_light),
                            ThemeMode.DARK to stringResource(R.string.theme_dark),
                        ),
                        selected = themeMode,
                        onSelect = { repository.setThemeMode(it) },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                InsetDivider(hasIconTile = true)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(56.dp)
                        .clickable { langDialogOpen = true }
                        .padding(horizontal = 18.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        IconTile(painterResource(R.drawable.ic_sn_language), IconTileTone.BLUE)
                        Text(
                            text = stringResource(R.string.settings_language),
                            color = c.textPrimary,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Text(
                            text = when (snapshot.language) {
                                "zh-CN" -> "简体中文"
                                "zh-TW" -> "繁體中文"
                                "en-US" -> "English"
                                "ja-JP" -> "日本語"
                                else -> stringResource(R.string.lang_system)
                            },
                            color = c.textTertiary,
                            fontSize = 13.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Icon(
                            painter = painterResource(R.drawable.ic_sn_chevron_right),
                            contentDescription = null,
                            tint = c.textTertiary,
                            modifier = Modifier.size(15.dp),
                        )
                    }
                }
            }
        }

        // Network Group (keep ONLY user-mandated certificate verification hint + locked engine warning)
        Column {
            GroupSectionLabel(stringResource(R.string.settings_group_network))
            StannumCard(cornerRadius = 20.dp) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 13.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        modifier = Modifier.weight(1f).padding(end = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        IconTile(painterResource(R.drawable.ic_sn_layers), IconTileTone.SLATE)
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = stringResource(R.string.label_engine),
                                color = c.textPrimary,
                                fontSize = 14.sp,
                                fontWeight = FontWeight.Medium,
                            )
                            AnimatedVisibility(
                                visible = engineLocked,
                                enter = expandVertically(tween(220, easing = MotionTokens.EaseDrawer)) + fadeIn(tween(180)),
                                exit = shrinkVertically(tween(180, easing = MotionTokens.EaseDrawer)) + fadeOut(tween(140)),
                            ) {
                                Text(
                                    text = stringResource(R.string.settings_engine_locked),
                                    color = c.warning,
                                    fontSize = 12.sp,
                                )
                            }
                        }
                    }
                    SlidingSegmentedControl(
                        options = listOf(
                            MobileTunnelEngine.STP to "STP",
                            MobileTunnelEngine.WG to "WG",
                        ),
                        selected = snapshot.engine,
                        enabled = !engineLocked,
                        onSelect = { scope.launch { repository.updateSettings(engine = it) } },
                        modifier = Modifier.width(120.dp),
                    )
                }
                InsetDivider(hasIconTile = true)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 13.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            IconTile(painterResource(R.drawable.ic_sn_split_route), IconTileTone.INDIGO)
                            Text(
                                text = stringResource(R.string.label_tunnel_mode),
                                color = c.textPrimary,
                                fontSize = 14.sp,
                                fontWeight = FontWeight.Medium,
                            )
                        }
                        AnimatedVisibility(
                            visible = snapshot.tunnelMode == MobileTunnelMode.RULE,
                            enter = slideInHorizontally(tween(240, easing = MotionTokens.EaseDrawer)) { it / 2 } +
                                fadeIn(tween(200)) +
                                expandHorizontally(tween(240, easing = MotionTokens.EaseDrawer)),
                            exit = slideOutHorizontally(tween(200, easing = MotionTokens.EaseDrawer)) { it / 2 } +
                                fadeOut(tween(160)) +
                                shrinkHorizontally(tween(200, easing = MotionTokens.EaseDrawer)),
                        ) {
                            DesktopLinkButton(
                                text = stringResource(R.string.settings_rules_btn),
                                fontSize = 13f,
                                onClick = onOpenSplitRules,
                            )
                        }
                    }
                    SlidingSegmentedControl(
                        options = listOf(
                            MobileTunnelMode.RULE to stringResource(R.string.mode_rule),
                            MobileTunnelMode.GLOBAL to stringResource(R.string.mode_global),
                        ),
                        selected = snapshot.tunnelMode,
                        onSelect = { scope.launch { repository.updateSettings(tunnelMode = it) } },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                InsetDivider(hasIconTile = true)
                DesktopSwitchSettingRow(
                    painter = painterResource(R.drawable.ic_sn_bolt),
                    tone = IconTileTone.AMBER,
                    title = stringResource(R.string.setting_mtu_opt),
                    checked = snapshot.mtuOptimize,
                    onCheckedChange = { scope.launch { repository.updateSettings(mtuOptimize = it) } },
                )
                InsetDivider(hasIconTile = true)
                DesktopSwitchSettingRow(
                    painter = painterResource(R.drawable.ic_sn_nav_connection),
                    tone = IconTileTone.BLUE,
                    title = stringResource(R.string.setting_tls_verify),
                    subtitle = stringResource(R.string.setting_tls_verify_desc),
                    checked = snapshot.tlsVerify,
                    onCheckedChange = { scope.launch { repository.updateSettings(tlsVerify = it) } },
                )
            }
        }
        Spacer(Modifier.height(4.dp))
    }

    if (langDialogOpen) {
        StannumDialog(
            title = stringResource(R.string.settings_language),
            onDismiss = { langDialogOpen = false },
            maxWidth = 360.dp,
            footer = {
                DesktopSecondaryButton(
                    text = stringResource(R.string.common_close),
                    compact = true,
                    onClick = { langDialogOpen = false },
                )
            },
        ) {
            StannumCard(cornerRadius = 10.dp) {
                listOf(
                    "system" to stringResource(R.string.lang_system),
                    "zh-CN" to "简体中文",
                    "zh-TW" to "繁體中文",
                    "en-US" to "English",
                    "ja-JP" to "日本語",
                ).forEachIndexed { idx, (tag, label) ->
                    if (idx > 0) InsetDivider()
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                langDialogOpen = false
                                scope.launch { repository.updateSettings(language = tag) }
                            }
                            .padding(horizontal = 16.dp, vertical = 13.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(label, color = c.textPrimary, fontSize = 13.5.sp)
                        if (snapshot.language == tag) {
                            Icon(
                                imageVector = Icons.Rounded.Check,
                                contentDescription = null,
                                tint = c.brand,
                                modifier = Modifier.size(16.dp),
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun DesktopSwitchSettingRow(
    painter: Painter,
    tone: IconTileTone,
    title: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    subtitle: String? = null,
) {
    val c = LocalStannumColors.current
    val haptics = LocalHapticFeedback.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable {
                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                onCheckedChange(!checked)
            }
            .padding(horizontal = 18.dp, vertical = if (subtitle != null) 13.dp else 14.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            modifier = Modifier.weight(1f).padding(end = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            IconTile(painter, tone)
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = title,
                    color = c.textPrimary,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Medium,
                    lineHeight = 19.sp,
                )
                if (!subtitle.isNullOrBlank()) {
                    Text(
                        text = subtitle,
                        color = c.textTertiary,
                        fontSize = 12.sp,
                        lineHeight = 16.sp,
                    )
                }
            }
        }
        DesktopSwitch(
            checked = checked,
            onCheckedChange = onCheckedChange,
        )
    }
}
