package com.stannum.sslvpn.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AltRoute
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.DarkMode
import androidx.compose.material.icons.rounded.FlashOn
import androidx.compose.material.icons.rounded.Language
import androidx.compose.material.icons.rounded.Layers
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material.icons.rounded.Sync
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.GroupSectionLabel
import com.stannum.sslvpn.ui.components.IconTile
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.InsetGroupedCard
import com.stannum.sslvpn.ui.components.SlidingSegmentedControl
import com.stannum.sslvpn.ui.theme.IconTileTone
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import com.stannum.sslvpn.ui.theme.MotionTokens
import com.stannum.sslvpn.ui.theme.ThemeMode
import kotlinx.coroutines.launch
import uniffi.stannum_android_ffi.MobileConnectionStatus
import uniffi.stannum_android_ffi.MobileSnapshot
import uniffi.stannum_android_ffi.MobileTunnelEngine
import uniffi.stannum_android_ffi.MobileTunnelMode

@OptIn(ExperimentalMaterial3Api::class)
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
    var langSheetOpen by remember { mutableStateOf(false) }

    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(
            text = stringResource(R.string.tab_settings),
            color = c.textPrimary,
            fontSize = 22.sp,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = (-0.44).sp,
        )

        // General Group
        Column {
            GroupSectionLabel(stringResource(R.string.settings_group_general))
            InsetGroupedCard {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        IconTile(Icons.Rounded.DarkMode, IconTileTone.INDIGO)
                        Text(stringResource(R.string.settings_theme), color = c.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                    }
                    SlidingSegmentedControl(
                        options = listOf(
                            ThemeMode.SYSTEM to stringResource(R.string.theme_system),
                            ThemeMode.LIGHT to stringResource(R.string.theme_light),
                            ThemeMode.DARK to stringResource(R.string.theme_dark),
                        ),
                        selected = themeMode,
                        onSelect = { repository.setThemeMode(it) },
                    )
                }
                InsetDivider(hasIconTile = true)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { langSheetOpen = true }
                        .padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        IconTile(Icons.Rounded.Language, IconTileTone.BLUE)
                        Text(stringResource(R.string.settings_language), color = c.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                    }
                    Row(verticalAlignment = Alignment.CenterVertically) {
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
                        )
                        Icon(Icons.Rounded.ChevronRight, contentDescription = null, tint = c.textTertiary)
                    }
                }
                InsetDivider(hasIconTile = true)
                SettingsSwitchRow(
                    icon = Icons.Rounded.Sync,
                    tone = IconTileTone.GREEN,
                    title = stringResource(R.string.setting_auto_reconnect),
                    subtitle = stringResource(R.string.setting_auto_reconnect_desc),
                    checked = snapshot.autoReconnect,
                    onCheckedChange = { scope.launch { repository.updateSettings(autoReconnect = it) } },
                )
            }
        }

        // Network Group
        Column {
            GroupSectionLabel(stringResource(R.string.settings_group_network))
            InsetGroupedCard {
                Column(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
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
                            IconTile(Icons.Rounded.Layers, IconTileTone.SLATE)
                            Column {
                                Text(stringResource(R.string.label_engine), color = c.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                                if (engineLocked) {
                                    Text(stringResource(R.string.settings_engine_locked), color = c.warning, fontSize = 12.sp)
                                }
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
                    )
                }
                InsetDivider(hasIconTile = true)
                Column(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        IconTile(Icons.Rounded.AltRoute, IconTileTone.INDIGO)
                        Text(stringResource(R.string.label_tunnel_mode), color = c.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                    }
                    SlidingSegmentedControl(
                        options = listOf(
                            MobileTunnelMode.GLOBAL to stringResource(R.string.mode_global),
                            MobileTunnelMode.RULE to stringResource(R.string.mode_rule),
                        ),
                        selected = snapshot.tunnelMode,
                        onSelect = { scope.launch { repository.updateSettings(tunnelMode = it) } },
                    )
                    AnimatedVisibility(
                        visible = snapshot.tunnelMode == MobileTunnelMode.RULE,
                        enter = fadeIn(tween(MotionTokens.QUICK_MS, easing = MotionTokens.EaseOutStrong)) + expandVertically(),
                        exit = fadeOut(tween(MotionTokens.EXIT_MS)) + shrinkVertically(),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onOpenSplitRules() }
                                .padding(top = 6.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = stringResource(R.string.split_configure_apps, snapshot.splitRules.count { it.enabled }),
                                color = c.brand,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Medium,
                            )
                            Icon(Icons.Rounded.ChevronRight, contentDescription = null, tint = c.brand)
                        }
                    }
                }
                InsetDivider(hasIconTile = true)
                SettingsSwitchRow(
                    icon = Icons.Rounded.FlashOn,
                    tone = IconTileTone.AMBER,
                    title = stringResource(R.string.setting_mtu_opt),
                    subtitle = "1380 MTU",
                    checked = snapshot.mtuOptimize,
                    onCheckedChange = { scope.launch { repository.updateSettings(mtuOptimize = it) } },
                )
                InsetDivider(hasIconTile = true)
                SettingsSwitchRow(
                    icon = Icons.Rounded.Shield,
                    tone = IconTileTone.BLUE,
                    title = stringResource(R.string.setting_tls_verify),
                    subtitle = stringResource(R.string.setting_tls_verify_desc),
                    checked = snapshot.tlsVerify,
                    onCheckedChange = { scope.launch { repository.updateSettings(tlsVerify = it) } },
                )
            }
        }
    }

    if (langSheetOpen) {
        ModalBottomSheet(
            onDismissRequest = { langSheetOpen = false },
            containerColor = c.surface,
        ) {
            Column(modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 8.dp)) {
                Text(stringResource(R.string.settings_language), color = c.textPrimary, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                Spacer(Modifier.height(10.dp))
                InsetGroupedCard {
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
                                    langSheetOpen = false
                                    scope.launch { repository.updateSettings(language = tag) }
                                }
                                .padding(horizontal = 16.dp, vertical = 14.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(label, color = c.textPrimary, fontSize = 14.sp)
                            if (snapshot.language == tag) {
                                Icon(Icons.Rounded.Check, contentDescription = null, tint = c.brand)
                            }
                        }
                    }
                }
                Spacer(Modifier.height(18.dp))
            }
        }
    }
}

@Composable
internal fun SettingsSwitchRow(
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
            .padding(horizontal = 16.dp, vertical = 12.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            modifier = Modifier.weight(1f).padding(end = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            IconTile(icon, tone)
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(title, color = c.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                Text(subtitle, color = c.textTertiary, fontSize = 12.sp, lineHeight = 16.sp)
            }
        }
        Switch(
            checked = checked,
            onCheckedChange = onCheckedChange,
            colors = SwitchDefaults.colors(
                checkedThumbColor = c.onBrand,
                checkedTrackColor = c.brand,
            ),
        )
    }
}
