package io.github.arynta.arynta

import android.content.Intent
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

// Reicht Einladungslinks (https://arynta.github.io/AryntaSpielesammlung/?raum=…) an Dart weiter,
// siehe app/lib/data/services/device/device_io.dart.
class MainActivity : FlutterActivity() {
    private var links: MethodChannel? = null

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        links = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "arynta/links").apply {
            setMethodCallHandler { call, result ->
                if (call.method == "initialLink") result.success(intent?.dataString) else result.notImplemented()
            }
        }
    }

    // Die App lief schon (launchMode singleTop): der neue Link kommt hier an.
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        intent.dataString?.let { links?.invokeMethod("link", it) }
    }
}
