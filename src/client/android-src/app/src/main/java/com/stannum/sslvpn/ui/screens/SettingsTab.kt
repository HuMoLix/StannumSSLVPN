package com.stannum.sslvpn.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkHorizontally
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
import androidx.compose.material.icons.outlined.AltRoute
import androidx.compose.material.icons.outlined.Bolt
import androidx.compose.material.icons.outlined.DarkMode
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.Language
import androidx.compose.material.icons.outlined.Layers
import androidx.compose.material.icons.outlined.Sync
import androidx.compose.material.icons.outlined.VerifiedUser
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
import androidx.compose.ui.graphics.vector.ImageVector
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
        Text(
            text = stringResource(R.string.tab_settings),
            color = c.textPrimary,
            fontSize = 20.sp,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = (-0.4).sp,
        )

        // General Group (.settings-group)
        Column {
            GroupSectionLabel(stringResource(R.string.settings_group_general))
            StannumCard {
                DesktopSwitchSettingRow(
                    icon = Icons.Outlined.Sync,
                    tone = IconTileTone.GREEN,
                    title = stringResource(R.string.setting_auto_reconnect),
                    subtitle = stringResource(R.string.setting_auto_reconnect_desc),
                    checked = snapshot.autoReconnect,
                    onCheckedChange = { scope.launch { repository.updateSettings(autoReconnect = it) } },
                )
                InsetDivider(hasIconTile = true)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        IconTile(Icons.Outlined.DarkMode, IconTileTone.INDIGO)
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = stringResource(R.string.settings_theme),
                                color = c.textPrimary,
                                fontSize = 13.5.sp,
                                fontWeight = FontWeight.Medium,
                            )
                            Text(
                                text = stringResource(R.string.settings_theme_desc),
                                color = c.textTertiary,
                                fontSize = 12.sp,
                                lineHeight = 16.sp,
                            )
                        }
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
                        .clickable { langDialogOpen = true }
                        .padding(horizontal = 18.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        modifier = Modifier.weight(1f).padding(end = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        IconTile(Icons.Outlined.Language, IconTileTone.BLUE)
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = stringResource(R.string.settings_language),
                                color = c.textPrimary,
                                fontSize = 13.5.sp,
                                fontWeight = FontWeight.Medium,
                            )
                            Text(
                                text = stringResource(R.string.settings_language_desc),
                                color = c.textTertiary,
                                fontSize = 12.sp,
                                lineHeight = 16.sp,
                            )
                        }
                    }
                    // Desktop Naive UI NSelect box trigger
                    Row(
                        modifier = Modifier
                            .height(34.dp)
                            .widthIn(min = 108.dp)
                            .clip(RoundedCornerShape(10.dp))
                            .background(c.inputBg)
                            .border(1.dp, c.borderDefault, RoundedCornerShape(10.dp))
                            .padding(start = 11.dp, end = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            text = when (snapshot.language) {
                                "zh-CN" -> "简体中文"
                                "zh-TW" -> "繁體中文"
                                "en-US" -> "English"
                                "ja-JP" -> "日本語"
                                else -> stringResource(R.string.lang_system)
                            },
                            color = c.textPrimary,
                            fontSize = 12.5.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Spacer(Modifier.width(6.dp))
                        Icon(
                            imageVector = Icons.Outlined.KeyboardArrowDown,
                            contentDescription = null,
                            tint = c.textTertiary,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }
        }

        // Network Group (.settings-group)
        Column {
            GroupSectionLabel(stringResource(R.string.settings_group_network))
            StannumCard {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        modifier = Modifier.weight(1f).padding(end = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        IconTile(Icons.Outlined.Layers, IconTileTone.SLATE)
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = stringResource(R.string.label_engine),
                                color = c.textPrimary,
                                fontSize = 13.5.sp,
                                fontWeight = FontWeight.Medium,
                            )
                            Text(
                                text = if (engineLocked) stringResource(R.string.settings_engine_locked)
                                else stringResource(R.string.settings_engine_desc),
                                color = if (engineLocked) c.warning else c.textTertiary,
                                fontSize = 12.sp,
                                lineHeight = 16.sp,
                            )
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
                        modifier = Modifier.width(114.dp),
                    )
                }
                InsetDivider(hasIconTile = true)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp, vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Row(
                            modifier = Modifier.weight(1f).padding(end = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            IconTile(Icons.Outlined.AltRoute, IconTileTone.INDIGO)
                            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                Text(
                                    text = stringResource(R.string.label_tunnel_mode),
                                    color = c.textPrimary,
                                    fontSize = 13.5.sp,
                                    fontWeight = FontWeight.Medium,
                                )
                                Text(
                                    text = stringResource(R.string.settings_tunnel_mode_desc),
                                    color = c.textTertiary,
                                    fontSize = 12.sp,
                                    lineHeight = 16.sp,
                                )
                            }
                        }
                        AnimatedVisibility(
                            visible = snapshot.tunnelMode == MobileTunnelMode.RULE,
                            enter = fadeIn(tween(MotionTokens.QUICK_MS)) + expandHorizontally(),
                            exit = fadeOut(tween(MotionTokens.EXIT_MS)) + shrinkHorizontally(),
                        ) {
                            DesktopLinkButton(
                                text = stringResource(R.string.settings_rules_btn),
                                fontSize = 12.5f,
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
                    icon = Icons.Outlined.Bolt,
                    tone = IconTileTone.AMBER,
                    title = stringResource(R.string.setting_mtu_opt),
                    subtitle = stringResource(R.string.settings_mtu_desc),
                    checked = snapshot.mtuOptimize,
                    onCheckedChange = { scope.launch { repository.updateSettings(mtuOptimize = it) } },
                )
                InsetDivider(hasIconTile = true)
                DesktopSwitchSettingRow(
                    icon = Icons.Outlined.VerifiedUser,
                    tone = IconTileTone.BLUE,
                    title = stringResource(R.string.setting_tls_verify),
                    subtitle = stringResource(R.string.setting_tls_verify_desc),
                    checked = snapshot.tlsVerify,
                    onCheckedChange = { scope.launch { repository.updateSettings(tlsVerify = it) } },
                )
            }
        }

        // Desktop Footnote (.sn-footnote)
        Text(
            text = stringResource(R.string.settings_footnote),
            color = c.textTertiary,
            fontSize = 11.5.sp,
            modifier = Modifier.padding(horizontal = 4.dp, vertical = 2.dp),
        )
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
    icon: ImageVector,
    tone: IconTileTone,
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable { onCheckedChange(!checked) }
            .padding(horizontal = 18.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            modifier = Modifier.weight(1f).padding(end = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            IconTile(icon, tone)
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = title,
                    color = c.textPrimary,
                    fontSize = 13.5.sp,
                    fontWeight = FontWeight.Medium,
                    lineHeight = 18.sp,
                )
                Text(
                    text = subtitle,
                    color = c.textTertiary,
                    fontSize = 12.sp,
                    lineHeight = 16.sp,
                )
            }
        }
        DesktopSwitch(
            checked = checked,
            onCheckedChange = onCheckedChange,
        )
    }
}
