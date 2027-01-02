package com.stannum.sslvpn.ui.screens

import android.content.Intent
import android.os.Build
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.BugReport
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.PhoneAndroid
import androidx.compose.material.icons.rounded.SystemUpdate
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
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
import com.stannum.sslvpn.ui.components.GroupSectionLabel
import com.stannum.sslvpn.ui.components.HoldToConfirmButton
import com.stannum.sslvpn.ui.components.IconTile
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.InsetGroupedCard
import com.stannum.sslvpn.ui.components.PrimaryActionButton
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

    val copiedToast = stringResource(R.string.toast_copied)
    val unboundToast = stringResource(R.string.toast_unbound)

    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(
            text = stringResource(R.string.tab_about),
            color = c.textPrimary,
            fontSize = 22.sp,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = (-0.44).sp,
        )

        // Version Group
        Column {
            GroupSectionLabel(stringResource(R.string.about_group_version))
            InsetGroupedCard {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(stringResource(R.string.label_version), color = c.textSecondary, fontSize = 12.5.sp)
                        TabularMonoText(
                            text = snapshot.appVersion,
                            color = c.textPrimary,
                            style = TextStyle(fontSize = 13.5.sp, fontWeight = FontWeight.SemiBold),
                        )
                    }
                    OutlinedButton(
                        enabled = !checkingUpdate,
                        shape = RoundedCornerShape(8.dp),
                        onClick = {
                            checkingUpdate = true
                            scope.launch {
                                repository.checkUpdate()
                                checkingUpdate = false
                            }
                        },
                    ) {
                        Icon(Icons.Rounded.SystemUpdate, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.size(6.dp))
                        Text(stringResource(R.string.action_check_update), fontSize = 12.sp)
                    }
                }
                InsetDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 6.dp, top = 8.dp, bottom = 8.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(stringResource(R.string.label_build_hash), color = c.textSecondary, fontSize = 13.5.sp)
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        TabularMonoText(
                            text = snapshot.buildHash.take(16),
                            color = c.textPrimary,
                            style = TextStyle(fontSize = 12.5.sp),
                        )
                        IconButton(
                            onClick = {
                                clipboard.setText(AnnotatedString(snapshot.buildHash))
                                repository.showToast(copiedToast, ToastTone.SUCCESS)
                            },
                            modifier = Modifier.size(32.dp),
                        ) {
                            Icon(Icons.Rounded.ContentCopy, contentDescription = null, tint = c.textTertiary, modifier = Modifier.size(15.dp))
                        }
                    }
                }
                InsetDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(stringResource(R.string.about_runtime), color = c.textSecondary, fontSize = 13.5.sp)
                    TabularMonoText(
                        text = "Android ${Build.VERSION.RELEASE} · ${Build.SUPPORTED_ABIS.firstOrNull() ?: "unknown"}",
                        color = c.textPrimary,
                        style = TextStyle(fontSize = 12.5.sp),
                    )
                }
            }
        }

        // Diagnostics Group
        Column {
            GroupSectionLabel(stringResource(R.string.about_group_diag))
            InsetGroupedCard {
                SettingsSwitchRow(
                    icon = Icons.Rounded.BugReport,
                    tone = IconTileTone.SLATE,
                    title = stringResource(R.string.about_debug_mode),
                    subtitle = stringResource(R.string.about_debug_mode_desc),
                    checked = snapshot.debugMode,
                    onCheckedChange = { scope.launch { repository.setDebugMode(it) } },
                )
                InsetDivider(hasIconTile = true)
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                        modifier = Modifier.weight(1f),
                    ) {
                        IconTile(Icons.Rounded.Description, IconTileTone.BLUE)
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(stringResource(R.string.action_export_logs), color = c.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                            Text(stringResource(R.string.about_logs_desc), color = c.textTertiary, fontSize = 12.sp)
                        }
                    }
                    OutlinedButton(
                        shape = RoundedCornerShape(8.dp),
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
                    ) {
                        Text(stringResource(R.string.common_share), fontSize = 12.sp)
                    }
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
                        IconTile(Icons.Rounded.PhoneAndroid, IconTileTone.RED)
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(stringResource(R.string.about_device_binding), color = c.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.Medium)
                            TabularMonoText(
                                text = "${snapshot.machineId.take(20)}… · ${snapshot.unbindRemaining}/${snapshot.unbindQuota}",
                                color = c.textTertiary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                style = TextStyle(fontSize = 12.sp),
                            )
                        }
                    }
                    HoldToConfirmButton(
                        label = stringResource(R.string.about_unbind_hold),
                        holdingLabel = stringResource(R.string.about_unbind_holding),
                        enabled = snapshot.deviceBound && snapshot.unbindRemaining > 0u,
                        onConfirmed = {
                            onDisconnectBeforeUnbind()
                            scope.launch {
                                val res = repository.unbindDevice()
                                if (res.isSuccess) {
                                    repository.showToast(unboundToast, ToastTone.SUCCESS)
                                }
                            }
                        },
                    )
                }
            }
        }
    }

    updateCheck?.let { check ->
        UpdateSheet(
            check = check,
            onOpenRelease = { url -> runCatching { uriHandler.openUri(url) } },
            onDismiss = { repository.clearUpdateCheck() },
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun UpdateSheet(
    check: MobileUpdateCheck,
    onOpenRelease: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    val c = LocalStannumColors.current
    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = c.surface,
    ) {
        Column(
            modifier = Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(stringResource(R.string.update_title), color = c.textPrimary, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
            Text(check.message, color = c.textSecondary, fontSize = 13.5.sp)
            InsetGroupedCard {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(stringResource(R.string.label_version), color = c.textSecondary, fontSize = 13.sp)
                    TabularMonoText(check.currentVersion, color = c.textPrimary, style = TextStyle(fontSize = 13.sp))
                }
                InsetDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(stringResource(R.string.update_required_version), color = c.textSecondary, fontSize = 13.sp)
                    TabularMonoText(check.requiredVersion, color = c.brand, style = TextStyle(fontSize = 13.sp, fontWeight = FontWeight.SemiBold))
                }
                InsetDivider()
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(stringResource(R.string.update_server_version), color = c.textSecondary, fontSize = 13.sp)
                    TabularMonoText(check.serverVersion, color = c.textPrimary, style = TextStyle(fontSize = 13.sp))
                }
            }
            if (check.hasUpdate) {
                PrimaryActionButton(
                    text = stringResource(R.string.update_open_release),
                    modifier = Modifier.fillMaxWidth(),
                    onClick = { onOpenRelease(check.releaseUrl) },
                )
            } else {
                PrimaryActionButton(
                    text = stringResource(R.string.common_close),
                    modifier = Modifier.fillMaxWidth(),
                    onClick = onDismiss,
                )
            }
            Spacer(Modifier.height(14.dp))
        }
    }
}
