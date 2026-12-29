// WebSocket öffnen und aufgeben, im Browser anders als auf dem Handy.
export 'socket_io.dart' if (dart.library.js_interop) 'socket_web.dart';
