package com.stannum.sslvpn.ui.screens

import android.content.Intent
import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.BugReport
import androidx.compose.material.icons.outlined.ContentCopy
import androidx.compose.material.icons.outlined.Devices
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.DesktopDangerSoftButton
import com.stannum.sslvpn.ui.components.DesktopDangerSolidButton
import com.stannum.sslvpn.ui.components.DesktopIconButton
import com.stannum.sslvpn.ui.components.DesktopPrimaryButton
import com.stannum.sslvpn.ui.components.DesktopSecondaryButton
import com.stannum.sslvpn.ui.components.GroupSectionLabel
import com.stannum.sslvpn.ui.components.IconTile
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.StannumCard
import com.stannum.sslvpn.ui.components.StannumDialog
import com.stannum.sslvpn.ui.components.StannumTextField
import com.stannum.sslvpn.ui.components.TabularMonoText
import com.stannum.sslvpn.ui.components.ToastTone
import com.stannum.sslvpn.ui.theme.IconTileTone
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import kotlinx.coroutines.launch
import uniffi.stannum_android_ffi.MobileSnapshot
import uniffi.stannum_android_ffi.MobileUpdateCheck
import java.io.File

@Composable
fun AboutTab(
    snapshot: MobileSnapshot,
    repository: StannumRepository,
    onDisconnectBeforeUnbind: () -> Unit,
) {
    val c = LocalStannumColors.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val clipboard = LocalClipboardManager.current
    val uriHandler = LocalUriHandler.current
    val updateCheck by repository.updateCheck.collectAsState()
    var checkingUpdate by remember { mutableStateOf(false) }
    var unbindDialogOpen by remember { mutableStateOf(false) }

    val copiedToast = stringResource(R.string.toast_copied)
    val unboundToast = stringResource(R.string.toast_unbound)

    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text(
            text = stringResource(R.string.tab_about),
            color = c.textPrimary,
            fontSize = 20.sp,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = (-0.4).sp,
        )

        // Version Info Group (.about-group)
        Column {
            GroupSectionLabel(stringResource(R.string.about_group_version))
            StannumCard {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(48.dp)
                        .padding(horizontal = 18.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stringResource(R.string.label_version),
                        color = c.textSecondary,
                        fontSize = 13.sp,
                    )
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        TabularMonoText(
                            text = snapshot.appVersion,
                            color = c.textPrimary,
                            style = TextStyle(fontSize = 13.5.sp, fontWeight = FontWeight.Medium),
                        )
                        DesktopSecondaryButton(
                            text = stringResource(R.string.action_check_update),
                            compact = true,
                            loading = checkingUpdate,
                            enabled = !checkingUpdate,
                            onClick = {
                                checkingUpdate = true
                                scope.launch {
                                    repository.checkUpdate()
                                    checkingUpdate = false
                                }
                            },
                        )
                    }
                }
                InsetDivider()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(48.dp)
                        .padding(start = 18.dp, end = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stringResource(R.string.label_build_hash),
                        color = c.textSecondary,
                        fontSize = 13.sp,
                    )
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        TabularMonoText(
                            text = snapshot.buildHash.take(20),
                            color = c.textPrimary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            style = TextStyle(fontSize = 12.5.sp, fontWeight = FontWeight.Medium),
                        )
                        DesktopIconButton(
                            icon = Icons.Outlined.ContentCopy,
                            contentDescription = stringResource(R.string.common_copy),
                            size = 26.dp,
                            iconSize = 14.dp,
                            onClick = {
                                clipboard.setText(AnnotatedString(snapshot.buildHash))
                                repository.showToast(copiedToast, ToastTone.SUCCESS)
                            },
                        )
                    }
                }
                InsetDivider()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(48.dp)
                        .padding(horizontal = 18.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stringResource(R.string.about_runtime),
                        color = c.textSecondary,
                        fontSize = 13.sp,
                    )
                    TabularMonoText(
                        text = "Android ${Build.VERSION.RELEASE} · ${Build.SUPPORTED_ABIS.firstOrNull() ?: "unknown"}",
                        color = c.textPrimary,
                        style = TextStyle(fontSize = 12.5.sp, fontWeight = FontWeight.Medium),
                    )
                }
            }
        }

        // Diagnostics Group (1:1 AboutView.vue)
        Column {
            GroupSectionLabel(stringResource(R.string.about_group_diag))
            StannumCard {
                DesktopSwitchSettingRow(
                    icon = Icons.Outlined.BugReport,
                    tone = IconTileTone.SLATE,
                    title = stringResource(R.string.about_debug_mode),
                    subtitle = stringResource(R.string.about_debug_mode_desc),
                    checked = snapshot.debugMode,
                    onCheckedChange = { scope.launch { repository.setDebugMode(it) } },
                )
                InsetDivider(hasIconTile = true)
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
                        IconTile(Icons.Outlined.Download, IconTileTone.BLUE)
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = stringResource(R.string.action_export_logs),
                                color = c.textPrimary,
                                fontSize = 13.5.sp,
                                fontWeight = FontWeight.Medium,
                            )
                            Text(
                                text = stringResource(R.string.about_logs_desc),
                                color = c.textTertiary,
                                fontSize = 12.sp,
                                lineHeight = 16.sp,
                            )
                        }
                    }
                    DesktopPrimaryButton(
                        text = stringResource(R.string.about_export_now),
                        compact = true,
                        onClick = {
                            scope.launch {
                                repository.exportLogs().onSuccess { path ->
                                    runCatching {
                                        val file = File(path)
                                        val uri = FileProvider.getUriForFile(
                                            context,
                                            "${context.packageName}.fileprovider",
                                            file,
                                        )
                                        val share = Intent(Intent.ACTION_SEND).apply {
                                            type = "text/plain"
                                            putExtra(Intent.EXTRA_STREAM, uri)
                                            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                                        }
                                        context.startActivity(Intent.createChooser(share, file.name))
                                    }.onFailure {
                                        repository.showToast(path, ToastTone.INFO)
                                    }
                                }.onFailure { err ->
                                    repository.showToast(err.message ?: "export failed", ToastTone.ERROR)
                                }
                            }
                        },
                    )
                }
                InsetDivider(hasIconTile = true)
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
                        IconTile(Icons.Outlined.Devices, IconTileTone.RED)
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = stringResource(R.string.about_device_binding),
                                color = c.textPrimary,
                                fontSize = 13.5.sp,
                                fontWeight = FontWeight.Medium,
                            )
                            Text(
                                text = stringResource(
                                    R.string.about_device_binding_desc,
                                    snapshot.unbindQuota.toInt(),
                                    snapshot.unbindRemaining.toInt(),
                                ),
                                color = c.textTertiary,
                                fontSize = 12.sp,
                                lineHeight = 16.sp,
                            )
                        }
                    }
                    DesktopDangerSoftButton(
                        text = stringResource(R.string.about_unbind_btn),
                        compact = true,
                        enabled = snapshot.deviceBound && snapshot.unbindRemaining > 0u,
                        onClick = { unbindDialogOpen = true },
                    )
                }
            }
        }
    }

    // Desktop UnbindDeviceModal.vue confirmation dialog with typed phrase
    if (unbindDialogOpen) {
        val confirmPhrase = stringResource(R.string.unbind_confirm_phrase)
        var phraseInput by remember { mutableStateOf("") }
        var busy by remember { mutableStateOf(false) }
        val matched = phraseInput.trim() == confirmPhrase

        StannumDialog(
            title = stringResource(R.string.unbind_title),
            dismissible = !busy,
            onDismiss = { unbindDialogOpen = false },
            footer = {
                DesktopSecondaryButton(
                    text = stringResource(R.string.common_cancel),
                    enabled = !busy,
                    compact = true,
                    onClick = { unbindDialogOpen = false },
                )
                DesktopDangerSolidButton(
                    text = confirmPhrase,
                    enabled = matched && !busy,
                    loading = busy,
                    height = 30.dp,
                    onClick = {
                        busy = true
                        onDisconnectBeforeUnbind()
                        scope.launch {
                            val res = repository.unbindDevice()
                            busy = false
                            if (res.isSuccess) {
                                unbindDialogOpen = false
                                repository.showToast(unboundToast, ToastTone.SUCCESS)
                            }
                        }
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
                        .background(c.dangerBg),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Rounded.ErrorOutline,
                        contentDescription = null,
                        tint = c.danger,
                        modifier = Modifier.size(19.dp),
                    )
                }
                Text(
                    text = stringResource(R.string.unbind_limit, snapshot.unbindQuota.toInt()),
                    color = c.textPrimary,
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Medium,
                )
            }
            Text(
                text = stringResource(R.string.unbind_desc, confirmPhrase),
                color = c.textSecondary,
                fontSize = 13.sp,
                lineHeight = 19.sp,
            )
            StannumTextField(
                value = phraseInput,
                onValueChange = { phraseInput = it },
                placeholder = stringResource(R.string.unbind_placeholder, confirmPhrase),
                compact = true,
                enabled = !busy,
            )
        }
    }

    updateCheck?.let { check ->
        UpdateDialog(
            check = check,
            onOpenRelease = { url -> runCatching { uriHandler.openUri(url) } },
            onDismiss = { repository.clearUpdateCheck() },
        )
    }
}

@Composable
fun UpdateDialog(
    check: MobileUpdateCheck,
    onOpenRelease: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val c = LocalStannumColors.current
    StannumDialog(
        title = stringResource(R.string.update_title),
        onDismiss = onDismiss,
        footer = {
            if (check.hasUpdate) {
                DesktopSecondaryButton(
                    text = stringResource(R.string.common_close),
                    compact = true,
                    onClick = onDismiss,
                )
                DesktopPrimaryButton(
                    text = stringResource(R.string.update_open_release),
                    compact = true,
                    onClick = { onOpenRelease(check.releaseUrl) },
                )
            } else {
                DesktopPrimaryButton(
                    text = stringResource(R.string.common_close),
                    compact = true,
                    onClick = onDismiss,
                )
            }
        },
    ) {
        Text(
            text = check.message,
            color = c.textSecondary,
            fontSize = 13.sp,
            lineHeight = 19.sp,
        )
        StannumCard(cornerRadius = 10.dp) {
            Column(
                modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                UpdateMetaRow(stringResource(R.string.label_version), check.currentVersion, c.textPrimary)
                InsetDivider()
                UpdateMetaRow(stringResource(R.string.update_required_version), check.requiredVersion, c.brand)
                InsetDivider()
                UpdateMetaRow(stringResource(R.string.update_server_version), check.serverVersion, c.textPrimary)
            }
        }
    }
}

@Composable
private fun UpdateMetaRow(label: String, value: String, valueColor: androidx.compose.ui.graphics.Color) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = c.textTertiary, fontSize = 12.5.sp)
        TabularMonoText(
            text = value,
            color = valueColor,
            style = TextStyle(fontSize = 12.5.sp, fontWeight = FontWeight.Medium),
        )
    }
}
