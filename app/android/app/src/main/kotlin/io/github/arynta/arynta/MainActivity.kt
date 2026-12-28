package io.github.arynta.arynta

import android.content.Intent
import android.view.WindowManager
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

// Gegenstück zu app/lib/data/services/device/device_io.dart: reicht Einladungslinks
// (https://arynta.github.io/AryntaSpielesammlung/?raum=…) an Dart weiter und lässt im Spiel das Display an.
class MainActivity : FlutterActivity() {
    private var links: MethodChannel? = null

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        links = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "arynta/links").apply {
            setMethodCallHandler { call, result ->
                if (call.method == "initialLink") result.success(intent?.dataString) else result.notImplemented()
            }
        }
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "arynta/device").setMethodCallHandler { call, result ->
            when (call.method) {
                "keepScreenOn" -> keepScreenOn(call.arguments == true)
                else -> return@setMethodCallHandler result.notImplemented()
            }
            result.success(null)
        }
    }

    private fun keepScreenOn(on: Boolean) {
        if (on) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    }

    // Die App lief schon (launchMode singleTop): der neue Link kommt hier an.
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        intent.dataString?.let { links?.invokeMethod("link", it) }
    }
}
