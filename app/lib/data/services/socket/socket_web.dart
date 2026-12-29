import 'package:web_socket_channel/html.dart';
import 'package:web_socket_channel/web_socket_channel.dart';

WebSocketChannel connectSocket(Uri url) => HtmlWebSocketChannel.connect(url);

/// `channel.sink.close()` wirkt erst, wenn die Verbindung steht. Browser bauen aber pro Server nur eine Verbindung
/// gleichzeitig auf: Ein hängender Versuch würde alle weiteren blockieren und muss deshalb sofort enden.
void abandonSocket(WebSocketChannel channel) => (channel as HtmlWebSocketChannel).innerWebSocket.close();
