package com.stannum.sslvpn.ui.screens

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.DesktopDangerSoftButton
import com.stannum.sslvpn.ui.components.DesktopIconButton
import com.stannum.sslvpn.ui.components.DesktopLinkButton
import com.stannum.sslvpn.ui.components.DesktopPrimaryButton
import com.stannum.sslvpn.ui.components.DesktopSecondaryButton
import com.stannum.sslvpn.ui.components.GroupSectionLabel
import com.stannum.sslvpn.ui.components.IconTile
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.RoleCornerBadge
import com.stannum.sslvpn.ui.components.StannumCard
import com.stannum.sslvpn.ui.components.StannumDialog
import com.stannum.sslvpn.ui.components.StannumTagWarning
import com.stannum.sslvpn.ui.components.StannumTextField
import com.stannum.sslvpn.ui.components.TabularMonoText
import com.stannum.sslvpn.ui.components.ToastTone
import com.stannum.sslvpn.ui.components.UserAvatarView
import com.stannum.sslvpn.ui.theme.IconTileTone
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import kotlinx.coroutines.launch
import uniffi.stannum_android_ffi.MobileSnapshot

private const val INFINITE_DURATION_DAYS = 1000 * 365

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun ProfileTab(
    snapshot: MobileSnapshot,
    repository: StannumRepository,
    onOpenAdmin: (() -> Unit)? = null,
    onRequestLogout: () -> Unit = {},
) {
    val c = LocalStannumColors.current
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    val clipboard = LocalClipboardManager.current
    val avatarBitmap by repository.avatarBitmap.collectAsState()

    var showKey by remember { mutableStateOf(false) }
    var historyDialogOpen by remember { mutableStateOf(false) }
    var changePwdOpen by remember { mutableStateOf(false) }

    val copiedToast = stringResource(R.string.toast_copied)
    val pwdChangedToast = stringResource(R.string.toast_pwd_changed)

    val avatarPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.GetContent(),
    ) { uri ->
        if (uri != null) {
            scope.launch { repository.saveAvatarFromUri(uri) }
        }
    }

    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        // Account Header Card (no duplicate top title; already shown in HomeScreen top bar)
        StannumCard(cornerRadius = 20.dp) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 18.dp, vertical = 18.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    modifier = Modifier.weight(1f).padding(end = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    Box(modifier = Modifier.size(58.dp)) {
                        UserAvatarView(
                            bitmap = avatarBitmap,
                            sizeDp = 56.dp,
                            iconSizeDp = 28.dp,
                        )
                        RoleCornerBadge(
                            role = snapshot.role,
                            modifier = Modifier.align(Alignment.BottomEnd),
                        )
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        Text(
                            text = snapshot.username,
                            color = c.textPrimary,
                            fontSize = 18.sp,
                            fontWeight = FontWeight.SemiBold,
                            letterSpacing = (-0.2).sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (snapshot.maxDeviceCount == 0u) {
                            val parts = stringResource(
                                R.string.profile_bound_devices,
                                snapshot.boundDeviceCount.toInt(),
                                "__INF__",
                            ).split("__INF__")
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                TabularMonoText(
                                    text = parts.getOrElse(0) { "" }.trimEnd(),
                                    color = c.textTertiary,
                                    style = TextStyle(fontSize = 12.sp),
                                )
                                Icon(
                                    painter = painterResource(R.drawable.ic_sn_infinity),
                                    contentDescription = stringResource(R.string.common_unlimited),
                                    tint = c.textTertiary,
                                    modifier = Modifier.size(16.dp),
                                )
                                TabularMonoText(
                                    text = parts.getOrElse(1) { "" }.trimStart(),
                                    color = c.textTertiary,
                                    style = TextStyle(fontSize = 12.sp),
                                )
                            }
                        } else {
                            TabularMonoText(
                                text = stringResource(
                                    R.string.profile_bound_devices,
                                    snapshot.boundDeviceCount.toInt(),
                                    snapshot.maxDeviceCount.toString(),
                                ),
                                color = c.textTertiary,
                                style = TextStyle(fontSize = 12.sp),
                            )
                        }
                    }
                }
                DesktopSecondaryButton(
                    text = stringResource(R.string.profile_change_avatar),
                    compact = true,
                    onClick = { avatarPicker.launch("image/*") },
                )
            }
        }

        // License Info Group (.profile-group)
        Column {
            GroupSectionLabel(stringResource(R.string.profile_group_license))
            StannumCard {
                ProfileKvRow(
                    label = stringResource(R.string.profile_activated_at),
                    value = snapshot.activatedAt
                        .takeIf { it.isNotBlank() && it != "免激活" }
                        ?.let(::formatDateTime)
                        ?: "-",
                    muted = snapshot.activatedAt.isBlank() || snapshot.activatedAt == "免激活",
                )
                InsetDivider()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 48.dp)
                        .padding(horizontal = 18.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stringResource(R.string.label_expires),
                        color = c.textSecondary,
                        fontSize = 13.sp,
                    )
                    if (snapshot.daysRemaining > INFINITE_DURATION_DAYS) {
                        Icon(
                            painter = painterResource(R.drawable.ic_sn_infinity),
                            contentDescription = stringResource(R.string.common_unlimited),
                            tint = c.textPrimary,
                            modifier = Modifier.size(21.dp),
                        )
                    } else {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            TabularMonoText(
                                text = snapshot.expiresAt.takeIf { it.isNotBlank() }?.let(::formatDateTime) ?: "-",
                                color = c.textPrimary,
                                style = TextStyle(fontSize = 13.5.sp, fontWeight = FontWeight.Medium),
                            )
                            if (snapshot.daysRemaining < 7) {
                                StannumTagWarning(
                                    text = if (snapshot.daysRemaining <= 0) stringResource(R.string.profile_expired)
                                    else "${snapshot.daysRemaining}d",
                                    expired = snapshot.daysRemaining <= 0,
                                )
                            }
                        }
                    }
                }
                InsetDivider()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 48.dp)
                        .padding(horizontal = 18.dp, vertical = 10.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stringResource(R.string.profile_speed_limit),
                        color = c.textSecondary,
                        fontSize = 13.sp,
                    )
                    if (snapshot.speedLimitMbs == null) {
                        Icon(
                            painter = painterResource(R.drawable.ic_sn_infinity),
                            contentDescription = stringResource(R.string.common_unlimited),
                            tint = c.textPrimary,
                            modifier = Modifier.size(21.dp),
                        )
                    } else {
                        TabularMonoText(
                            text = "${snapshot.speedLimitMbs} MB/s",
                            color = c.textPrimary,
                            style = TextStyle(fontSize = 13.5.sp, fontWeight = FontWeight.Medium),
                        )
                    }
                }
                InsetDivider()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 48.dp)
                        .combinedClickable(
                            enabled = snapshot.licenseKeyFull.isNotBlank(),
                            onClick = {},
                            onLongClick = {
                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                clipboard.setText(AnnotatedString(snapshot.licenseKeyFull))
                                repository.showToast(copiedToast, ToastTone.SUCCESS)
                            },
                        )
                        .padding(start = 18.dp, end = 14.dp, top = 8.dp, bottom = 8.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stringResource(R.string.field_activation_code),
                        color = c.textSecondary,
                        fontSize = 13.sp,
                        modifier = Modifier.padding(end = 8.dp),
                    )
                    if (snapshot.licenseKeyFull.isBlank()) {
                        TabularMonoText(
                            text = "-",
                            color = c.textTertiary,
                            style = TextStyle(fontSize = 13.5.sp, fontWeight = FontWeight.Medium),
                        )
                    } else {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            TabularMonoText(
                                text = if (showKey) snapshot.licenseKeyFull else snapshot.licenseKeyMasked,
                                color = c.textPrimary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                style = TextStyle(fontSize = 12.sp, fontWeight = FontWeight.Medium),
                            )
                            DesktopIconButton(
                                painter = painterResource(if (showKey) R.drawable.ic_sn_eye_off else R.drawable.ic_sn_eye),
                                contentDescription = null,
                                size = 26.dp,
                                iconSize = 15.dp,
                                onClick = { showKey = !showKey },
                            )
                            VerticalDivider(
                                modifier = Modifier.height(16.dp).padding(horizontal = 6.dp),
                                thickness = 1.dp,
                                color = c.rowDivider,
                            )
                            DesktopLinkButton(
                                text = stringResource(R.string.profile_license_history),
                                onClick = { historyDialogOpen = true },
                            )
                        }
                    }
                }
            }
        }

        // Dedicated Admin Console Card (moved here exclusively for mobile admins)
        if (onOpenAdmin != null) {
            StannumCard(cornerRadius = 20.dp) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(56.dp)
                        .clickable { onOpenAdmin() }
                        .padding(horizontal = 18.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        IconTile(
                            painter = painterResource(R.drawable.ic_sn_admin_grid),
                            tone = IconTileTone.INDIGO,
                        )
                        Text(
                            text = stringResource(R.string.admin_title),
                            color = c.textPrimary,
                            fontSize = 14.sp,
                            fontWeight = FontWeight.Medium,
                        )
                    }
                    Icon(
                        painter = painterResource(R.drawable.ic_sn_chevron_right),
                        contentDescription = null,
                        tint = c.textTertiary,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }
        }

        // Security Group (single clean row — zero redundant description)
        Column {
            GroupSectionLabel(stringResource(R.string.profile_group_security))
            StannumCard(cornerRadius = 20.dp) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(54.dp)
                        .padding(horizontal = 18.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = stringResource(R.string.profile_login_password),
                        color = c.textPrimary,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.Medium,
                    )
                    DesktopSecondaryButton(
                        text = stringResource(R.string.profile_change_password),
                        compact = true,
                        onClick = { changePwdOpen = true },
                    )
                }
            }
        }

        // Clean full-width Sign Out button (placed safely on Profile tab)
        DesktopDangerSoftButton(
            text = stringResource(R.string.action_logout),
            height = 44.dp,
            modifier = Modifier.fillMaxWidth(),
            onClick = onRequestLogout,
        )

        // Minimal tappable Device ID footnote (removed redundant "contact admin" copy)
        Box(
            modifier = Modifier.fillMaxWidth().padding(top = 2.dp, bottom = 6.dp),
            contentAlignment = Alignment.Center,
        ) {
            TabularMonoText(
                text = stringResource(R.string.profile_machine_id, snapshot.machineId.take(20)),
                color = c.textTertiary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                style = TextStyle(fontSize = 11.sp),
                modifier = Modifier.combinedClickable(
                    onClick = {},
                    onLongClick = {
                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                        clipboard.setText(AnnotatedString(snapshot.machineId))
                        repository.showToast(copiedToast, ToastTone.SUCCESS)
                    },
                ),
            )
        }
    }

    // License History Desktop Dialog (matches LicenseHistoryModal.vue)
    if (historyDialogOpen) {
        StannumDialog(
            title = stringResource(R.string.profile_license_history),
            onDismiss = { historyDialogOpen = false },
            maxWidth = 520.dp,
            footer = {
                DesktopSecondaryButton(
                    text = stringResource(R.string.common_close),
                    compact = true,
                    onClick = { historyDialogOpen = false },
                )
            },
        ) {
            if (snapshot.licenseHistory.isEmpty()) {
                Text(
                    text = stringResource(R.string.common_empty),
                    color = c.textTertiary,
                    fontSize = 13.sp,
                    modifier = Modifier.padding(vertical = 18.dp),
                )
            } else {
                StannumCard(cornerRadius = 10.dp) {
                    Row(
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(stringResource(R.string.field_activation_code), color = c.textTertiary, fontSize = 11.5.sp, fontWeight = FontWeight.Medium)
                        Text(stringResource(R.string.profile_activated_at), color = c.textTertiary, fontSize = 11.5.sp, fontWeight = FontWeight.Medium)
                    }
                    HorizontalDivider(thickness = 1.dp, color = c.borderSubtle)
                    snapshot.licenseHistory.forEachIndexed { idx, rec ->
                        if (idx > 0) InsetDivider()
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .combinedClickable(
                                    onClick = {},
                                    onLongClick = {
                                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                        clipboard.setText(AnnotatedString(rec.licenseKey))
                                        repository.showToast(copiedToast, ToastTone.SUCCESS)
                                    },
                                )
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(
                                modifier = Modifier.weight(1f).padding(end = 8.dp),
                                verticalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                TabularMonoText(
                                    text = rec.licenseKey,
                                    color = c.textPrimary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    style = TextStyle(fontSize = 12.5.sp, fontWeight = FontWeight.Medium),
                                )
                                TabularMonoText(
                                    text = rec.duration,
                                    color = c.brand,
                                    style = TextStyle(fontSize = 11.5.sp),
                                )
                            }
                            TabularMonoText(
                                text = formatDateTime(rec.activatedAt),
                                color = c.textTertiary,
                                style = TextStyle(fontSize = 11.5.sp),
                            )
                        }
                    }
                }
            }
        }
    }

    // Change Password Desktop Dialog (matches ChangePasswordModal.vue)
    if (changePwdOpen) {
        var newPwd by remember { mutableStateOf("") }
        var confirmPwd by remember { mutableStateOf("") }
        var errMsg by remember { mutableStateOf("") }
        var saving by remember { mutableStateOf(false) }
        val errMin = stringResource(R.string.pwd_err_min)
        val errMismatch = stringResource(R.string.pwd_err_mismatch)

        StannumDialog(
            title = stringResource(R.string.profile_change_password),
            dismissible = !saving,
            onDismiss = { changePwdOpen = false },
            footer = {
                DesktopSecondaryButton(
                    text = stringResource(R.string.common_cancel),
                    enabled = !saving,
                    compact = true,
                    onClick = { changePwdOpen = false },
                )
                DesktopPrimaryButton(
                    text = stringResource(R.string.common_save),
                    loading = saving,
                    enabled = !saving,
                    compact = true,
                    onClick = {
                        when {
                            newPwd.length < 8 || !newPwd.any { it.isLetter() } || !newPwd.any { it.isDigit() } -> errMsg = errMin
                            newPwd != confirmPwd -> errMsg = errMismatch
                            else -> {
                                saving = true
                                scope.launch {
                                    val res = repository.changePassword(newPwd)
                                    saving = false
                                    if (res.isSuccess) {
                                        changePwdOpen = false
                                        repository.showToast(pwdChangedToast, ToastTone.SUCCESS)
                                    } else {
                                        errMsg = res.exceptionOrNull()?.message.orEmpty()
                                    }
                                }
                            }
                        }
                    },
                )
            },
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(stringResource(R.string.pwd_new), color = c.textSecondary, fontSize = 12.5.sp, fontWeight = FontWeight.Medium)
                StannumTextField(
                    value = newPwd,
                    onValueChange = { newPwd = it; errMsg = "" },
                    placeholder = stringResource(R.string.pwd_new),
                    compact = true,
                    leadingPainter = painterResource(R.drawable.ic_sn_lock),
                    visualTransformation = PasswordVisualTransformation(),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                )
            }
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text(stringResource(R.string.pwd_confirm), color = c.textSecondary, fontSize = 12.5.sp, fontWeight = FontWeight.Medium)
                StannumTextField(
                    value = confirmPwd,
                    onValueChange = { confirmPwd = it; errMsg = "" },
                    placeholder = stringResource(R.string.pwd_confirm),
                    compact = true,
                    leadingPainter = painterResource(R.drawable.ic_sn_lock),
                    visualTransformation = PasswordVisualTransformation(),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                )
            }
            if (errMsg.isNotBlank()) {
                Text(
                    text = errMsg,
                    color = c.danger,
                    fontSize = 12.sp,
                )
            }
        }
    }
}

@Composable
private fun ProfileKvRow(
    label: String,
    value: String,
    muted: Boolean = false,
) {
    val c = LocalStannumColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 48.dp)
            .padding(horizontal = 18.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = c.textSecondary, fontSize = 13.sp)
        TabularMonoText(
            text = value,
            color = if (muted) c.textTertiary else c.textPrimary,
            style = TextStyle(fontSize = 13.5.sp, fontWeight = FontWeight.Medium),
        )
    }
}

private fun formatDateTime(raw: String): String {
    val m = Regex("""^(\d{4}-\d{2}-\d{2})_(\d{2})-(\d{2})""").find(raw)
    return if (m != null) "${m.groupValues[1]} ${m.groupValues[2]}:${m.groupValues[3]}"
    else raw.replace('_', ' ')
}
