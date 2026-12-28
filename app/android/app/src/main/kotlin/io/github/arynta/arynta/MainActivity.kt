package io.github.arynta.arynta

import android.content.Intent
import android.media.AudioManager
import android.media.ToneGenerator
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.util.Log
import android.view.WindowManager
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

// Gegenstück zu app/lib/data/services/device/device_io.dart: reicht Einladungslinks
// (https://arynta.github.io/AryntaSpielesammlung/?raum=…) an Dart weiter, lässt im Spiel das Display an,
// tönt und vibriert.
class MainActivity : FlutterActivity() {
    private var links: MethodChannel? = null
    private var tones: ToneGenerator? = null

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
                "beep" -> beep()
                "vibrate" -> vibrate()
                else -> return@setMethodCallHandler result.notImplemented()
            }
            result.success(null)
        }
    }

    private fun keepScreenOn(on: Boolean) {
        if (on) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    }

    // Android wirft hier eine RuntimeException, wenn alle Tonspuren belegt sind. Das Spiel läuft dann ohne Ton weiter.
    private fun beep() {
        try {
            val generator = tones ?: ToneGenerator(AudioManager.STREAM_MUSIC, TONE_VOLUME).also { tones = it }
            generator.startTone(ToneGenerator.TONE_PROP_BEEP2)
        } catch (error: RuntimeException) {
            Log.w("Arynta", "Ton nicht verfügbar", error)
        }
    }

    private fun vibrate() {
        val vibrator = getSystemService(Vibrator::class.java) ?: return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            vibrator.vibrate(VibrationEffect.createOneShot(VIBRATION_MS, VibrationEffect.DEFAULT_AMPLITUDE))
        } else {
            @Suppress("DEPRECATION")
            vibrator.vibrate(VIBRATION_MS)
        }
    }

    override fun onDestroy() {
        tones?.release()
        tones = null
        super.onDestroy()
    }

    // Die App lief schon (launchMode singleTop): der neue Link kommt hier an.
    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        intent.dataString?.let { links?.invokeMethod("link", it) }
    }

    private companion object {
        const val TONE_VOLUME = 90
        const val VIBRATION_MS = 200L
    }
}
