package me.yu7400ki.koton.aozora.network

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.os.Handler
import android.os.Looper

/** The network of the device. */
class Connectivity(context: Context) {
    private val manager = context.getSystemService(ConnectivityManager::class.java)

    fun isOnline(): Boolean = manager.activeNetwork != null

    /** Calls [action] on the main thread each time the device gets a network, and now if it has one. */
    fun onAvailable(action: () -> Unit) {
        val callback =
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) = action()
            }
        manager.registerDefaultNetworkCallback(callback, Handler(Looper.getMainLooper()))
    }
}
