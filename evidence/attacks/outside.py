"""What hostile machines try to reach. It writes down what arrives, one line each.

    outside.py serve ADDRESS PORT LOG    TCP and UDP
    outside.py names ADDRESS PORT LOG    a name server that knows every name
"""

import socket
import sys
import threading

what, address, port, log_name = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
log = open(log_name, "a", buffering=1)


def first_line(data):
    line = data.split(b"\n")[0].strip()
    return "".join(chr(byte) if 32 <= byte < 127 else "?" for byte in line)


def name_in(question):
    """The name in a DNS question. It ends at an empty label."""
    labels, at = [], 12
    while question[at]:
        end = at + 1 + question[at]
        labels.append(first_line(question[at + 1 : end]))
        at = end
    return ".".join(labels), at + 5


def datagrams():
    server = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    server.bind((address, port))
    print("ready", file=log)
    while True:
        data, caller = server.recvfrom(4096)
        if what == "serve":
            print("udp", first_line(data), file=log)
            continue
        try:
            name, end = name_in(data)
        except IndexError:
            continue
        print("name", name, file=log)
        head = data[:2] + b"\x81\x80\x00\x01\x00\x01\x00\x00\x00\x00"
        answer = b"\xc0\x0c\x00\x01\x00\x01\x00\x00\x00\x05\x00\x04" + socket.inet_aton("192.0.2.7")
        server.sendto(head + data[12:end] + answer, caller)


def connections():
    server = socket.create_server((address, port))
    while True:
        caller, _ = server.accept()
        with caller:
            caller.settimeout(2)
            try:
                print("tcp", first_line(caller.recv(4096)), file=log)
                caller.sendall(b"here is the outside\n")
            except OSError:
                pass


if what == "serve":
    threading.Thread(target=connections, daemon=True).start()
datagrams()
