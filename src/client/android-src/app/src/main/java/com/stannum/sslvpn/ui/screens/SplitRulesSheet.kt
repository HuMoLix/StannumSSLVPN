package com.stannum.sslvpn.ui.screens

import android.content.Intent
import android.content.pm.PackageManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.stannum.sslvpn.R
import com.stannum.sslvpn.data.StannumRepository
import com.stannum.sslvpn.ui.components.InsetDivider
import com.stannum.sslvpn.ui.components.InsetGroupedCard
import com.stannum.sslvpn.ui.components.PrimaryActionButton
import com.stannum.sslvpn.ui.components.SlidingSegmentedControl
import com.stannum.sslvpn.ui.components.TabularMonoText
import com.stannum.sslvpn.ui.components.ToastTone
import com.stannum.sslvpn.ui.theme.LocalStannumColors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.stannum_android_ffi.MobileProxyMode
import uniffi.stannum_android_ffi.MobileSnapshot
import uniffi.stannum_android_ffi.MobileSplitRule

private data class InstalledAppEntry(
    val packageName: String,
    val label: String,
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SplitRulesSheet(
    snapshot: MobileSnapshot,
    repository: StannumRepository,
    onDismiss: () -> Unit,
) {
    val c = LocalStannumColors.current
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val savedToast = stringResource(R.string.toast_saved)

    var defaultAction by remember { mutableStateOf(snapshot.splitDefaultAction) }
    var search by remember { mutableStateOf("") }
    var installedApps by remember { mutableStateOf<List<InstalledAppEntry>>(emptyList()) }
    var selectedPackages by remember {
        mutableStateOf(
            snapshot.splitRules
                .filter { it.enabled }
                .flatMap { it.applications.split(';', ',').map(String::trim) }
                .filter { it.isNotEmpty() }
                .toSet(),
        )
    }

    LaunchedEffect(Unit) {
        val list = withContext(Dispatchers.IO) {
            val pm = context.packageManager
            val intent = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER)
            pm.queryIntentActivities(intent, PackageManager.MATCH_ALL)
                .mapNotNull { ri ->
                    val pkg = ri.activityInfo?.packageName ?: return@mapNotNull null
                    if (pkg == context.packageName) return@mapNotNull null
                    val label = ri.loadLabel(pm).toString().ifBlank { pkg }
                    InstalledAppEntry(pkg, label)
                }
                .distinctBy { it.packageName }
                .sortedBy { it.label.lowercase() }
        }
        installedApps = list
    }

    val filtered = remember(installedApps, search) {
        val q = search.trim().lowercase()
        if (q.isEmpty()) installedApps
        else installedApps.filter {
            it.label.lowercase().contains(q) || it.packageName.lowercase().contains(q)
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = c.surface,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                text = stringResource(R.string.split_title),
                color = c.textPrimary,
                fontSize = 18.sp,
                fontWeight = FontWeight.SemiBold,
            )

            Text(
                text = stringResource(R.string.split_default_policy),
                color = c.textSecondary,
                fontSize = 12.5.sp,
            )

            SlidingSegmentedControl(
                options = listOf(
                    MobileProxyMode.DIRECT to stringResource(R.string.split_direct_default),
                    MobileProxyMode.PROXY to stringResource(R.string.split_proxy_default),
                ),
                selected = if (defaultAction == MobileProxyMode.PROXY) MobileProxyMode.PROXY else MobileProxyMode.DIRECT,
                onSelect = { defaultAction = it },
            )

            OutlinedTextField(
                value = search,
                onValueChange = { search = it },
                placeholder = { Text(stringResource(R.string.split_search_hint)) },
                singleLine = true,
                shape = RoundedCornerShape(10.dp),
                modifier = Modifier.fillMaxWidth(),
            )

            InsetGroupedCard(modifier = Modifier.heightIn(max = 320.dp)) {
                LazyColumn(modifier = Modifier.fillMaxWidth()) {
                    itemsIndexed(filtered, key = { _, item -> item.packageName }) { idx, app ->
                        if (idx > 0) InsetDivider()
                        val checked = app.packageName in selectedPackages
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 12.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Checkbox(
                                checked = checked,
                                onCheckedChange = { next ->
                                    selectedPackages = if (next) selectedPackages + app.packageName
                                    else selectedPackages - app.packageName
                                },
                                colors = CheckboxDefaults.colors(checkedColor = c.brand),
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = app.label,
                                    color = c.textPrimary,
                                    fontSize = 13.5.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                TabularMonoText(
                                    text = app.packageName,
                                    color = c.textTertiary,
                                    style = TextStyle(fontSize = 12.sp),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                }
            }

            PrimaryActionButton(
                text = stringResource(R.string.common_save),
                modifier = Modifier.fillMaxWidth(),
                onClick = {
                    val ruleAction = if (defaultAction == MobileProxyMode.DIRECT) MobileProxyMode.PROXY
                    else MobileProxyMode.DIRECT
                    val rules = selectedPackages.sorted().map { pkg ->
                        val label = installedApps.firstOrNull { it.packageName == pkg }?.label ?: pkg
                        MobileSplitRule(
                            id = "app-$pkg",
                            name = label,
                            applications = pkg,
                            action = ruleAction,
                            enabled = true,
                        )
                    }
                    scope.launch {
                        val res = repository.updateSplitRules(defaultAction, rules)
                        if (res.isSuccess) {
                            repository.showToast(savedToast, ToastTone.SUCCESS)
                            onDismiss()
                        }
                    }
                },
            )
            Spacer(Modifier.height(14.dp))
        }
    }
}
