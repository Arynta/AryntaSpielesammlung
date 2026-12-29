import 'package:web_socket_channel/web_socket_channel.dart';

WebSocketChannel connectSocket(Uri url) => WebSocketChannel.connect(url);

void abandonSocket(WebSocketChannel channel) => channel.sink.close().ignore();
