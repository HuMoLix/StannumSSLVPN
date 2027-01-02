package com.stannum.sslvpn.ui

import android.Manifest
import android.app.Activity
import android.net.VpnService
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import com.stannum.sslvpn.StannumApp
import com.stannum.sslvpn.ui.screens.HomeScreen
import com.stannum.sslvpn.ui.screens.LoginScreen
import com.stannum.sslvpn.ui.theme.StannumTheme
import com.stannum.sslvpn.vpn.StannumVpnService

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val repo = (application as StannumApp).repository

        setContent {
            StannumTheme {
                val snapshot by repo.snapshot.collectAsState()
                val stage by repo.stage.collectAsState()
                val errorMessage by repo.errorMessage.collectAsState()
                val snackbarHostState = remember { SnackbarHostState() }

                val notifPermission = rememberLauncherForActivityResult(
                    ActivityResultContracts.RequestPermission(),
                ) { }

                val vpnPermission = rememberLauncherForActivityResult(
                    ActivityResultContracts.StartActivityForResult(),
                ) { result ->
                    if (result.resultCode == Activity.RESULT_OK) {
                        StannumVpnService.startConnect(this)
                    }
                }

                LaunchedEffect(Unit) {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        notifPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
                    }
                }

                LaunchedEffect(errorMessage) {
                    val msg = errorMessage ?: return@LaunchedEffect
                    snackbarHostState.showSnackbar(msg)
                    repo.clearError()
                }

                Scaffold(snackbarHost = { SnackbarHost(snackbarHostState) }) { padding ->
                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(padding),
                    ) {
                        if (!snapshot.authenticated) {
                            LoginScreen(
                                snapshot = snapshot,
                                stage = stage,
                                repository = repo,
                            )
                        } else {
                            HomeScreen(
                                snapshot = snapshot,
                                stage = stage,
                                repository = repo,
                                onConnectRequested = {
                                    val prepare = VpnService.prepare(this@MainActivity)
                                    if (prepare != null) {
                                        vpnPermission.launch(prepare)
                                    } else {
                                        StannumVpnService.startConnect(this@MainActivity)
                                    }
                                },
                                onDisconnectRequested = {
                                    StannumVpnService.startDisconnect(this@MainActivity)
                                },
                            )
                        }
                    }
                }
            }
        }
    }
}
