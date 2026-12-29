package huter.home

import android.app.Application

class HuterApp : Application() {
    /** One for the whole app, so the tunnel outlives the screen. */
    val vpn by lazy { TravelVpn(this) }

    override fun onCreate() {
        super.onCreate()
        vpn.listenForAlwaysOn()
    }
}
