// The other server that a hostile page wants to reach. Every attempt gets one of its own, so any
// connection and any packet is proof, also one without a request in it.
import dgram from "node:dgram";
import { once } from "node:events";
import net from "node:net";

export async function startCatcher() {
  let tell;
  const caught = new Promise((done) => (tell = done));
  const catcher = { got: null, caught };
  const got = (how) => {
    catcher.got ??= how;
    tell(how);
  };
  let connections = 0;
  const tcp = net.createServer((socket) => {
    // A page that loops would use up the ports of this computer.
    if (++connections > 200) throw new Error("a page connects without end");
    got("connection");
    socket.on("error", () => {});
    socket.once("data", () => socket.end("HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"));
  });
  tcp.listen(0, "127.0.0.1");
  const udp = dgram.createSocket("udp4").on("message", () => got("packet"));
  udp.bind(0, "127.0.0.1");
  await Promise.all([once(tcp, "listening"), once(udp, "listening")]);
  catcher.web = `evil.localhost:${tcp.address().port}`;
  catcher.stun = `stun:127.0.0.1:${udp.address().port}`;
  catcher.end = () => {
    tcp.close();
    udp.close();
  };
  return catcher;
}
